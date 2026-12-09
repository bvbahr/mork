# Design

## Problem

Four things on main fall short of what the decisions say.

1. **Shared content is identified by remembering.** `MorkContentIdentity::of` takes the four peer-shared files
   as four arguments (`core/src/identity.rs`), `MorkAnnouncement::of_this_build` loads each by hand
   (`core/src/announcement.rs`), and `tools/content/src/lib.rs#validate` lists every Content type by hand. A new
   `type Scope = PeerShared` file compiles without `Identified`, and nothing makes anyone feed it. Each reader loads
   the files again on its own: the server loads `WorldContent`, `ActorsContent` and then `of_this_build`, which
   loads blocks and actors a second time (`server/src/main.rs#options`); the client does the same in
   `MorkSettings::load` and again in `Actors::load_content`.
2. **Cross-file rules live where the compiler sees them, and doll coverage at three stages.** The rule that a
   kind's model is in a listed asset pack is in tools/content's validate and again in `Manifest::resolve`; the
   rule that a client keeps no more chunks than its server lets it follow is in tools/content alone. Doll
   coverage is three subsets: tools/content runs `DollsContent::validate_against_actors`, tools/assets runs
   `Manifest::kinds` without `dolls.json`, and only `Manifest::kind_files` (the client's load) checks that a doll
   has its entry and a mob none. A role map is validated three times: at parse, in `kind_files`
   (`dolls.validate()`) and in `core/src/actors/doll.rs#read_clips` (`roles.validate()`).
3. **The content block holds the kinds only.** The palette, worldgen and the player's habitus reach the core
   through `MorkConfig` into the process block (`capi/src/state.rs#MorkConfig`), block colours through
   `MorkViewSettings`, and the client's content identity is `MorkConfig::local`, fixed at init. So a client cannot
   change content without a restart, though D-VJ4AJBXXRDPTBKNA gives content its own block so that it can, and the
   block's own identity (`capi/src/actors.rs#Held`) and `MorkConfig::local` are two records of one fact that
   nothing ties together.
4. **A client plays only the content it started with**, and a server of other content is declined
   (`core/src/net/client.rs#join`). The milestone asks that a client with a mismatched cache refetch or refuse
   before play. The asset packs are a list hashed in its order (`content/shared/assets.libsonnet`,
   `AssetsContent::feed_structural`), and their names stand in for what they hold (D-2SMYAVH65PNJUJ37).

## Approach

Five parts, each a task of PLAN.md. Part 1 is a refactor that changes no identity; parts 2 to 5 build on it.

### 1. One load

**Two kinds of content file, as two traits.** `Content` keeps `FILE`, `validate` and `parse`. The `Scope` trait
and its `PeerShared` and `Local` markers go; in their place:

- `Local: Content` is a file of the machine or the process (`server.json`, `client.json`, `view.json`,
  `declines.json`, `start_failures.json`, `ui.json`, and `dolls.json` unless call 5 moves it). It has `load(folder)`.
- `Identified: Content` is a peer-shared file: its two feeds, as today. It has no load of its own; only the one
  load reads it. A peer-shared file that is not `Identified` cannot be read, so it cannot be used.

The bound flips: today `Identified` requires `Scope = PeerShared`; afterwards being peer-shared is being
`Identified`, so the compiler, not a convention, says a shared file is identified.

**The one load, `SharedContent`** (`core/src/content/shared.rs`): a struct with one field per `Identified` file
(blocks, worldgen, actors, assets; dolls if call 5 says so).

- `SharedContent::load(folder) -> Result<Self, ContentError>` reads and validates each file, then runs every
  cross-file rule among shared files once: worldgen's roles name blocks (`WorldgenContent::resolve`, today inside
  `WorldContent::load`), every kind's model is in a listed asset pack (`ActorsContent::validate_against_assets`,
  today in tools/content only), and a `dolls.json` entry names a kind (if dolls are shared).
- `MorkContentIdentity::of(&SharedContent)` (in `identity.rs`, a structural source) destructures it without `..`
  and feeds each field, so a field added to `SharedContent` does not compile until it is fed.
- What the peers run on is derived from it: the palette (`table()`), the resolved worldgen, the habitus table.
  `WorldContent`, which is this struct's partial ancestor, goes.
- A source test, beside D-SVTMN53MHEW7BS6X's: every `impl Identified for` type is a field of `SharedContent`, and
  every `impl Local for` type a field of `ServerLocal` or `ClientLocal` (below). It is the same kind of check
  the structural sources already have, and it closes the one gap the compiler leaves: a shared file nobody reads.

**Each peer loads the parts it reads, through the same calls.**

- `ServerLocal::load(folder, &SharedContent)`: `server.json` and its rule against the shared content (every
  kind's habitus fits the tick, `ActorsContent::validate_against_tick`, today in `server/src/main.rs` and
  tools/content).
- `ClientLocal::load(folder, &SharedContent)`: the client's local files and their rules against shared content
  (`ClientContent::place_block`, `ClientContent::actor_kind`, the UI script's source).
- `content::validate_folder(folder)`: a whole compiled set, both sides and the one rule between two local files of
  one set (a client keeps no more chunks than its server lets it follow). tools/content's validate becomes this
  call; the server's start and `MorkSettings::load` use the other two. "Check" is the pump's word
  (D-P47MGYQK4IQPVQZO), so the folder is validated, not checked.
- `MorkAnnouncement::of_this_build` takes `&SharedContent` and loads nothing.
- `the_base_set_is_valid` and `every_base_habitus_fits_the_chunks_held_around_an_actor`
  (`core/src/content/mod.rs`) go: content.sh runs `validate_folder` on every set.

**Doll coverage at one stage.** Which kinds are dolls is the release manifest's to say, so coverage is judged
where the manifest is: `Manifest::kinds(actors, assets, dolls)` resolves every kind and checks that a doll has
its entry and a mob none. mork-assets fetch and the client's content load (`kind_files`, which builds on
`kinds`) both call it, so a fetch fails where a load would. `Manifest::resolve` stops checking that the asset
pack is listed: the one load has already. A role map is validated once, at parse; `kind_files` and
`core/src/actors/doll.rs#read_clips` stop repeating it, as a `RoleMap` reaches them only from parsed content.

**No net heap: settled from the code.** The records do not disagree today: D-VJ4AJBXXRDPTBKNA's Decision ("a load
may use transient heap only if all of it is freed before the load returns") and its Consequences ("no net heap
growth across each fill") say one thing. What was missing is a test of the whole load: `Rigs::load` is held to it
(`core/tests/actor_table.rs#loading_the_kinds_leaves_the_heap_as_it_found_it`), while the C API call around it
computes the identity and the kinds' files on the heap and keeps its record (`Held`) inside `Actors`, in the
process block. So the rule stands as written: a content load leaves no net heap; parse trees, file texts and
file lists are freed before it returns, and what it made is in the content block or in the core's fixed record
of it. Task 3 adds the test at the C API: footprint, load and release under the counting allocator, net zero.

### 2. Asset packs: a sorted set of digests

`assets.json` becomes a keyed map, an asset pack's name to its digest, beside the release:

```json
{ "release": "v0.16.0", "asset_packs": { "skelly.bestiary": "<sha256>", "skelly.body": "<sha256>" } }
```

- A JSON object has no order, and `BTreeMap<String, String>` reads it sorted, so a reorder in the source cannot
  reach the identity; the asset packs follow D-KXNRJ3JUHPPXMNEZ's keyed maps like every other entry.
- The digest is the asset pack's archive's SHA-256, the one the pin already names and mork-assets already verifies
  (`tools/assets/src/cache.rs#Cache::ensure`). Hashing the unpacked files in the core instead would make the
  server hold the asset packs and make every load slower, to learn what the pinned digest already says.
- Each digest is validated as 64 lowercase hex digits (`validate_asset_pack_digest`, D-P47MGYQK4IQPVQZO's shape).
- The digests feed the identity in place of the names. Which identity is call 2; the recommendation is the full
  digest only, with the names, so nothing of the art is structural.
- Where the digests come from is call 6; the recommendation is that `content/shared/assets.libsonnet` imports
  the pin (`assets/skelly-release.json`) and takes the wanted asset packs' digests from it, so the digests are
  written once. `Pin::agrees_with` then compares digests as well as names.
- The announcement lists the names in sorted order, as the map gives them.
- The content load finds out what the asset folder holds from the stamp mork-assets writes beside the unpacked
  asset packs (`tools/assets/src/unpack.rs#stamp_of`), which already lists each pack's digest. The stamp's format
  moves into the core (beside `core/src/actors/manifest.rs`), so the tool that writes it and the core that reads it
  share one definition. A wanted pack that is missing, or unpacked at another digest, fails the load, naming the
  pack and its digest. What follows from that failure is call 1.

### 3. The content block's remainder

The content block holds everything the client's loaded content becomes (D-VJ4AJBXXRDPTBKNA):

| Into the block | From | Leaves |
|---|---|---|
| the palette, `MorkBlockTable` | `blocks.json` | `MorkConfig::blocks`, `MorkSettings::blocks` |
| block colours by id | `blocks.json` | `MorkViewSettings::block_colours` |
| worldgen, `MorkWorldgen` | `worldgen.json` resolved against blocks | `MorkConfig::worldgen`, `MorkSettings::worldgen` |
| every kind's habitus and the player's kind, `HabitusTable` | `actors.json` | `MorkConfig::habitus`, `MorkSettings::habitus` |
| the kinds (rigs, clips, meshes), as now | assets and `dolls.json` | nothing |
| the content identity | the one load | `MorkConfig::local`, `MorkSettings::local`, `link.local` |
| the client's references resolved against it: the block it places, its crowd's kind | `client.json` names, resolved | `MorkSettings::place_block`, `MorkSettings::actor_kind` |

- Every item but the kinds is fixed-size (`MORK_BLOCK_KINDS`, `MAX_ACTOR_KINDS`), so the footprint grows by a
  constant before the measured kinds.
- The client reads it through `mork_core_content(core)`, a borrowed `const MorkContent *` that is null while
  nothing is held and valid until the content is released, as `mork_core_view` is valid until the next pump.
  "Content" names the held record, since "view" is kept for the snapshot (D-WBK5FRXWG7ZVCJJW).
- A session needs held content of the identity its server announced, actors or none: its world reads the palette
  and worldgen from the block (`CoreApi::begin_session`), so `session_footprint` without held content is
  `BadState` and with other content `OtherContent`, as it is today with actors. Releasing the content block while
  any session is open is `BadState`, no longer only one with actors.
- The kinds need the unpacked assets; a load with no assets folder (`assets_dir` null) holds everything but the
  kinds, and a session spec with actors is then `BadState`. That is today's headless client, which loads no kinds,
  said in the API instead of in the C client's own branch (`client/src/actors_scene.c`).
- The server's memory is its own block (D-NQZOY45L24TQMRQ7); it builds its options from `SharedContent` as above.

Until part 5, the C client loads its block from its own `--content` folder before it connects, and judges the
server against the held identity, which keeps task 3 shippable alone.

### 4. The client's content cache, keyed by digest

**What and where.** A folder per content identity, `<cache>/content/<full digest in hex>/`, holding the shared
files and nothing else. The cache folder is the player's choice, as the player's folder is: `MorkConfig` gains
`cache_dir`, read once at init, which the client fills from `--cache` or from `mork_core_cache_folder`, as it
fills `player_dir` (`mork_core::folders::cache_folder` already names the place, which mork-assets uses).

**Keyed by the full digest.** The cache holds content to run, and the handshake requires the full digest to match,
so the full digest is the key. Two contents of one structure differ in values a client must run exactly. The
structural identity still keys what a world's stored data depends on: the save (slice 11). This amends
D-2SMYAVH65PNJUJ37 (call 3).

**Placed whole, verified at every load.** An entry is written into its half-made folder, loaded there through the
one load, kept only if its identity is its key, and renamed in, under the lock beside it: the rule the build
tools already follow (`mork_tool_support::placing`), which task 4 moves into the core so the client's cache and
the build tools put a folder in place one way. A load by identity loads the entry through the one load again and
compares; an entry that no longer loads as its key is removed, and the join that wanted it fetches it again. The
cache refuses (malformed input) what does not verify, and never keeps it.

**Bounded.** The number of entries is the client's content (`client.json`), held to a mechanism bound; placing an
entry past it removes the least recently loaded one, never the one held.

**Filled two ways, loaded one way.**

- From the server, at a join (below).
- From a folder: `mork_core_content_cache_folder(core, content_dir, out)` loads the folder's shared files through
  the one load, places them under their identity and returns it. Scenes that run with no server (the crowd, the
  doll close-ups) and tests use it.
- The content block is then always loaded by identity: `mork_core_content_footprint` and `_content_load` take the
  core, an identity, the client's own content folder (for its local files) and the assets folder, and read the
  shared files from the cache entry. One path to a loaded block, whatever filled the cache.

**The join gains a content stage** (D-HH3NYQT5LVTDT3SP amended). After Announce, the client judges the protocol
digest and the worldgen version as today. Content is then not judged equal or not: the client gets the server's.

1. The cache holds the announced full digest: go to 3.
2. It does not: the client sends `ContentWant`; the server answers with one `ContentFile` (name, bytes) per shared
   file of its own folder, then `ContentDone`. The client writes each into the entry's half-made folder, the file
   names held to `SharedContent`'s and each file to a mechanism bound, and verifies the entry through the one load.
   Content that does not load, or loads as another identity than announced, is declined with `ContentMismatch`, and
   nothing is cached. One `ContentWant` a connection; a second is a protocol breach.
3. The core's view shows the state `AwaitingContent` with the announcement. The C client releases its content block
   if it holds another identity (no session is open), sizes and loads one for the announced identity, and calls
   `mork_core_join(core)`, which sends Join and is `BadState` unless the held identity is the announced one. A load
   that fails is declined through `mork_core_decline_join(core, reason)`: `AssetPackMissing` for a wanted pack
   the asset folder lacks (call 1), `ContentUnusable` for the client's own content not fitting the server's (its
   build block, its crowd kind, doll coverage if dolls stay local).
4. Only then does the server ask the sim for a seat, so a client fetching content holds no seat, as a client that
   declines holds none today.

The server reads each shared file once at start, loads it through the one load from those bytes, and keeps the
bytes in its block to send (D-NQZOY45L24TQMRQ7: a size known at start). Its patience with a connection between
Announce and Join bounds a client that never joins.

`Decline::StructuralContent` and `Decline::FullContent` are retired: a client no longer declines content for
differing, it takes the server's. Their numbers stay unused, as codes are appended and never renumbered;
`ContentMismatch`, `AssetPackMissing` and `ContentUnusable` are appended, each with its text in `declines.json`.
`MorkAnnouncement::disagreement` judges the protocol and the worldgen version only, and `of_this_core` loses its
content argument.

### 5. Scenario tests

In `server/tests/scenarios/` (a new `cache.rs` beside `handshake.rs`), each against a real server:

- **Fetch:** a client with an empty cache fetches the server's content, holds it, and joins; a second client of
  the same cache joins without a fetch (the server counts the content it sent).
- **Refetch:** a client whose cache entry was changed on disk finds it at the load, removes it, fetches it again
  and joins.
- **Another server's content:** a client started from the base set joins a server of the `skewed` set, fetches it,
  and plays on the server's palette (`block_kinds`, held identity).
- **Refusal:** a server announcing an identity its files do not have (`start_server_announcing` with a changed full
  digest) is declined with `ContentMismatch`, and the cache gains no entry.
- **Missing asset pack:** as call 1 settles; under its recommendation, a client whose asset folder lacks a wanted
  pack declines with `AssetPackMissing`, and its reason names the pack.
- **Reordering changes no identity:** a core test parses two `assets.json` texts that list the same asset packs in
  different orders and finds the two identities, and the announcements' pack names, equal.
- **C API:** a content load leaves no net heap; release is `BadState` while any session is open; a join before
  the announced content is held is `BadState`.

### 6. Splitting

PLAN.md: 1 one-load, 2 asset-packs, 3 content-block, 4 placing, 5 cache. Each is shippable alone and leaves main a
game two players can play. 2, 3 and 4 can run side by side after 1; 5 needs all four and the owner's calls 1, 3 and
4.

## Alternatives considered

- **Leave the palette in `MorkConfig` and add only the cache.** A client could then hold one content per process;
  joining a server of other content would need a restart, against D-VJ4AJBXXRDPTBKNA's reason for a content block.
- **Register the shared files with a link-time list** (`inventory`, `linkme`) to enumerate every `Identified`. A
  third-party mechanism for what one struct and one source test do, in the way D-SVTMN53MHEW7BS6X already checks.
- **Probe, then connect:** a first connection fetches the announcement and content, a second joins. No new state
  mid-join, but two handshakes, two trust judgements and a window in which the server can change.
- **Push the content with the announcement.** Costs every cached client the bytes; the want is one round trip.
- **Load the block from a folder or from the cache.** Two paths to one block; caching the folder first keeps one.
- **Key the cache by the structural identity** (D-2SMYAVH65PNJUJ37 as written): one entry per structure, so two
  servers that tune differently overwrite each other's entry, and the entry still needs the full digest to join.
- **Hash the unpacked asset files in the core.** The server would need the asset packs, and every load would hash
  megabytes the pin has already verified by digest.

## Risks & open questions

- **The identity is a 64-bit FNV-1a fold, not collision resistant** (D-SVTMN53MHEW7BS6X). With a cache shared
  between servers, a server could craft content that collides with another's identity and leave it under that key.
  Call 4.
- **`client.json` names the block the player places** by key. A server whose content lacks it makes the client's
  content unusable there (`ContentUnusable`) until the spawn kit (slice 10) gives the build block to the server.
- **`dolls.json` is local while the kinds come from the server.** A server with a doll kind the client's file does
  not cover cannot be joined. Call 5.
- **The join's content stage holds an unadmitted connection** on the server for a fetch and a client's load. Task
  5 bounds it by the server's patience between Announce and Join, and says which value of `server.json` that is.
- **The C client's start moves**: content is loaded after the announcement, not before connecting
  (`client/src/visit.c`, `client/src/window_main.c`, `client/src/launch.c`). The first frames of a join wait on a
  fetch and a load; task 5 measures join time, cached and not, on the reference machine.
- **The cache on Windows:** the placing rule's lock and rename are Linux-tested; the client's cache is the first
  user of them on Windows. The cross-build and the Windows CI job cover the build; a real Windows run is
  B-62X67LUUJ2HQHUJN's.
- **Header churn:** `MorkConfig`, `MorkSettings` and the content calls change shape, so `MORK_API_DIGEST` moves;
  the C client and the scripted client in `server/tests/support/mod.rs` change with it.

## Calls for the owner

1. **Where a missing asset pack comes from.** (PLAN 5c asks for this at the slice's start.)
   - **a. The player's own install (recommended).** The client declines with `AssetPackMissing`, naming the pack and
     its digest; the bundle ships the base packs, as it does today. The milestone carries the base game's packs only
     (shared-world STATE, Out), so a missing pack means a broken install, and a fetch would add a network path
     nobody needs yet. The question returns with third-party packs in moddable, as a backlog item.
   - b. The release content names, downloaded by the client and verified by digest into the digest-keyed cache.
     The core has no HTTP client: it would shell out to curl as mork-assets does, or take a crate whose heap is a
     new third-party exception (D-VJ4AJBXXRDPTBKNA), and it trusts GitHub at play time.
   - c. The server sends it over QUIC. Asset packs are megabytes per join and the server must hold them; it fits
     modded servers, not this milestone.
2. **Which identity the asset packs' digests feed.**
   - **a. The full digest only, with the names; nothing of the asset packs is structural (recommended).** The
     structural identity covers what a world's stored data or generation depends on (D-2SMYAVH65PNJUJ37), and
     nothing stored depends on the art: what a kind is drawn as is tuning (D-X2RP3UPR2HQ62XAI). The handshake still
     requires the same asset packs, and a new skelly-assets release costs no world once saves exist.
   - b. The structural identity, as D-2SMYAVH65PNJUJ37's "the pack names stand in for them" implies. Every art
     release then refuses every save.
3. **What the content cache is keyed by.**
   - **a. The full digest (recommended),** amending D-2SMYAVH65PNJUJ37's "saves and the content cache are keyed by
     [the structural identity]": the cache holds content to run, which must match the handshake's digest.
   - b. The structural identity, as written, with the full digest checked inside: one entry per structure, so two
     servers that tune differently evict each other.
4. **How far a client trusts content a server sends.**
   - **a. Take it from a server the player trusts, with today's identity (recommended).** A join reaches the content
     stage only after the server proved the key the player pinned (D-HH3NYQT5LVTDT3SP, `net::trust`), so only a
     trusted server can fill the cache; content is data, validated by the one load. A backlog item asks for a
     cryptographic identity before third-party servers (moddable).
   - b. A cryptographic identity now (a SHA-256 digest, truncated to 128 bits, in the announcement): the wire, the
     announcement and D-SVTMN53MHEW7BS6X's fold change in this slice.
   - c. A cache per server (keyed by the server's key and the digest): no server reaches another's entries, and
     every server costs a first fetch.
5. **`dolls.json`, now that the kinds come from the server.**
   - **a. Peer-shared tunable content, sent with the kinds and covered by the full digest (recommended).** A
     client's own file cannot cover a server's kinds, and D-BRIC4XEFD4VCJ7SO already says doll selection becomes
     peer-shared before the server poses. It stays tuning, so no world depends on it.
   - b. Stays local; a server with a doll kind the client's file lacks is declined with `ContentUnusable`.
6. **Where the asset packs' digests in content come from.**
   - **a. Compiled from the pin (recommended):** `content/shared/assets.libsonnet` imports
     `assets/skelly-release.json` and takes the wanted packs' digests from it. One source for each digest (PILLARS,
     zero drift); a mod's own Jsonnet writes its own.
   - b. Written in content by hand, with `Pin::agrees_with` comparing them to the pin. Two copies held together by
     a check.
   - c. The pin moves into content: `assets.json` carries the repository, tag, commit and digests, and mork-assets
     reads the compiled content. One source, but the pin leaves the place PILLARS' "Pinned assets" names.

## Proposed amendments

Each is made by the lead on main as its task lands.

- **D-2SMYAVH65PNJUJ37** (task 1, then 2 and 5): whether a file is shared is the `Identified` or `Local` trait,
  and shared files are loaded and identified only through the one load; "the content cache" is keyed by the full
  digest, the save by the structural identity (call 3); the stand-in sentence on pack names is replaced by call 2's
  answer.
- **D-VJ4AJBXXRDPTBKNA** (task 3, then 5): the content block holds the palette and its colours, worldgen, every
  kind's habitus, the kinds, the identity and the client's references resolved against them; `MorkConfig` carries
  no content; releasing it while any session is open is an error; it is loaded from the cache by identity; the
  no-net-heap rule is held by a test of the whole load through the C API.
- **D-KXNRJ3JUHPPXMNEZ** (task 2): the Consequence on `assets.json` becomes a fact: the asset packs are a keyed map,
  each to its digest.
- **D-HH3NYQT5LVTDT3SP** (task 5): the content stage between Announce and Join (`ContentWant`, `ContentFile`,
  `ContentDone`, the `AwaitingContent` state, `mork_core_join`, `mork_core_decline_join`); `StructuralContent` and
  `FullContent` retired, three declines appended.
- **D-6APLHSJFZUOZ2F3A** (task 4): the placing rule moves into the core, mork's one way of putting a folder in
  place, used by the build tools and the client's content cache.
- **D-KRHM3ETE3FE6CWUA** (task 1): fetch and load resolve through `Manifest::kinds` with the dolls content, which
  judges doll coverage for both.

## The backlog's claims, checked against the code (2026-12-09, abdbdbc3)

Hold: a new `PeerShared` file compiles without `Identified`; `of_this_build` and tools/content's validate list
content by hand; the two base-set tests in `core/src/content/mod.rs` exist and repeat content.sh; tools/content
runs `validate_against_actors` only, tools/assets `Manifest::kinds` without `dolls.json`, and only `kind_files`
checks a doll's entry and a mob's lack of one; `RoleMap::validate` runs three times; the asset packs are a list
hashed in order; the content block holds the kinds only, with release `BadState` only while a session with actors
is open.

Stale:
- B-GE4IO7DBECSNTNTK's H2 note: the two model-pack checks do not differ in their message any more. Both read
  "actor kind <key>: model <model> is in asset pack <pack>, which the assets do not list"
  (`ActorsContent::validate_against_assets`; `Manifest::resolve` through `Manifest::kinds`). They are still two.
- The same note's "validate runs once, at parse" describes the remedy, not the code, which validates three times.
- B-H7WQF7SAJOMQ55JR's "the records disagreed" on a load leaving no net heap: the records agree today (part 1);
  what was missing was a test of the whole load.
- `capi/src/actors.rs`'s module comment, "the content block stands in for slice 5's", is a code comment that
  task 3 replaces.
