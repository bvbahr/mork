# Design

Revised 2026-12-09 after the design review (scratchpad `U-MXTSFWNDMKIC4E7Y-design-review.md`, against main at
f61b9208); the account of today's code is checked again at 75503925. Revised 2026-12-10 with the owner's answers
of 2026-12-09 (asset-source: own-install; content-reach: per-server; "The owner's answers" below), and checked
against main at e7382431, with tasks 1 to 3 merged.

## Problem

Four things on main fall short of what the decisions say.

1. **Shared content is identified by remembering.** `MorkContentIdentity::of` takes the four peer-shared files
   as four arguments (`core/src/identity.rs`), `MorkAnnouncement::of_this_build` loads each by hand
   (`core/src/announcement.rs`), and `tools/content/src/lib.rs#validate` lists every Content type by hand. A new
   `type Scope = PeerShared` file compiles without `Identified`, and nothing makes anyone feed it. Each reader loads
   the files again on its own: the server loads `WorldContent`, `ActorsContent` and then `of_this_build`, which
   loads blocks and actors a second time (`server/src/main.rs#options`); the client does the same in
   `MorkSettings::load` and again in `Actors::load_content`. Settled by task 1 (one-load): the five shared files are
   `SharedFile`s, loaded and identified only through `SharedContent`, and each local file a `LocalFile` of a peer's
   load.
2. **Cross-file rules live where the compiler sees them, and doll coverage at three stages.** The rule that a
   kind's model is in a listed asset pack is in `ActorsContent::validate_against_assets` (called by tools/content)
   and again in `Manifest::resolve`; the rule that a client keeps no more chunks than its server lets it follow
   is in tools/content alone. Doll coverage is three subsets: tools/content runs
   `DollsContent::validate_against_actors`, tools/assets runs `Manifest::kinds` without `dolls.json`, and only
   `Manifest::kind_files` (the client's load) checks that a doll has its entry and a mob none. A role map is
   validated three times: at parse, in `kind_files` (`dolls.validate()`) and in
   `core/src/actors/doll.rs#read_clips` (`roles.validate()`).
3. **The content block holds the kinds only.** The palette, worldgen and the player's habitus reach the core
   through `MorkConfig` into the process block (`capi/src/state.rs#MorkConfig`), block colours through
   `MorkViewSettings`, and the client's content identity is `MorkConfig::local`, fixed at init. So a client cannot
   change content without a restart, though D-VJ4AJBXXRDPTBKNA gives content its own block so that it can, and the
   block's own identity (`capi/src/actors.rs#Held`) and `MorkConfig::local` are two records of one fact that
   nothing ties together.
4. **A client plays only the content it started with**, and a server of other content is declined
   (`core/src/net/client.rs#join`). The milestone asks that a client with a mismatched cache refetch or refuse
   before play. The asset packs are a list hashed in its order (`content/shared/assets.libsonnet`,
   `AssetsContent::feed_structural`), and their names stand in for what they hold (D-2SMYAVH65PNJUJ37). The
   asset-pack half settled by task 2 (asset-packs): `assets.json` is a keyed map of each asset pack's name to its
   archive's digest, beside the manifest's digest, all of it tuning, fed to the full digest only.

## Approach

Five parts, each one or two tasks of PLAN.md. Part 1 changes no behaviour but two values every peer computes alike
(the full identity, which `dolls.json` joins, and the protocol digest); parts 2 to 4 build on it in order.

### 1. One load

**Three traits where there is one marker.** `Content` declares `FILE`, `validate` and `Kind`. `LocalFile` and
`SharedFile`, together with `InLoad`, hold each file to its load. Local files parse through `Local::parse`; shared
files parse only inside `SharedContent`'s load. The `Scope` trait and its `PeerShared` and `Local` markers go; in
their place:

- `Local: Content` is a file of the machine or the process (`server.json`, `client.json`, `view.json`,
  `declines.json`, `start_failures.json`, `ui.json`): a `LocalFile` and a field of a peer's load. It has
  `parse` and `load(folder)`.
- `Identified: Content` is a peer-shared file: a `SharedFile` and a field of `SharedContent`. It requires
  `feed_tunable` only, and has no load of its own: only the one load reads it.
- `Structural: Identified` adds `feed_structural`, for a shared file some of whose values a world's stored data or
  generation depends on (D-2SMYAVH65PNJUJ37). `MorkContentIdentity::of` feeds every field's tunables and the
  `Structural` fields' structure.

Being peer-shared is being `Identified`, and being a structural source is being `Structural`. Blocks, worldgen and
actors implement `Structural`; assets and dolls implement `Identified` only. Task 2 removed assets from the
structural identity and `assets.rs` from `STRUCTURAL_SOURCES`. A shared file with no structural values does
not implement `Structural`, so its schema does not enter the structural identity. D-SVTMN53MHEW7BS6X's source test
keys on `impl Structural for`.

The classification is the compiler's, not a test's. The kinds are sealed, and `InLoad` is written by `in_load!`
beside each load, so a file of no kind, of no load's field, or of both does not compile; no text search is needed to
hold a file to its load or to keep a shared file's parsing in the one load (its private `parse`). `ServerLocal`,
`ClientLocal`, `ClientUi` (ui.json and the script, read once by `MorkUiSettings::load`) and `validate_folder` are in
`core/src/content/local.rs`, not `shared.rs`, as `shared.rs` is a protocol source and the local loads are not.

**The one load, `SharedContent`** (`core/src/content/shared.rs`): a struct with one field per `Identified` file:
blocks, worldgen, actors, assets and dolls. `dolls.json` becomes peer-shared tunable content here (decided below,
"Decided in the design").

- Its bytes are one **payload**: each shared file's compiled text, in `SharedContent`'s field order, each after
  its length (`u32`, little-endian). No file names, no count: the build fixes both. The payload is bounded by
  `MAX_SHARED_CONTENT_BYTES`, a mechanism bound sized from the base set with headroom (a test holds the base set
  under a quarter of it).
- `SharedContent::from_payload(&[u8]) -> Result<Self, ContentError>` splits the payload, parses and validates each
  file, then runs every cross-file rule among shared files once: worldgen's roles name blocks
  (`WorldgenContent::resolve`, today inside `WorldContent::load`), every kind's model is in a listed asset pack
  (`ActorsContent::validate_against_assets`), and every `dolls.json` entry names a kind
  (`DollsContent::validate_against_actors`).
- `SharedContent::load(folder)` reads the folder's shared files into a payload and calls `from_payload`, so a
  folder, a cache entry and a server's message are parsed by one path, and `payload()` gives the bytes back for
  the server and the cache. The same bytes are the server's, the wire's and the cache's, which is
  D-4YGMDV6C6WHJW46H's "one path makes one artefact, the same a server sends a client".
- `MorkContentIdentity::of(&SharedContent)` (in `identity.rs`) destructures it without `..` and feeds each field,
  so a field added to `SharedContent` does not compile until it is fed.
- What the peers run on is derived from it: the palette (`table()`), the resolved worldgen, the habitus table.
  `WorldContent`, this struct's partial ancestor, goes.

**Source test, beside D-SVTMN53MHEW7BS6X's:**

- **Protocol-source coverage** (`core/src/protocol.rs`'s tests): every file that implements `Identified` or
  `Structural`, together with `content/shared.rs` and `identity.rs`, is a protocol source.
  `mork_test_support::sources::agree` checks the sources as Rust.

**The shared files' schema is part of the protocol.** The shared files are now message payloads (part 4), so
`PROTOCOL_SOURCES` (`core/src/protocol.rs`) gains `content/shared.rs`, `identity.rs` and the sources of every
`Identified` type. Two builds that read content differently are then declined at `Hello` with `ProtocolDigest`,
before any fetch, with the true reason. This costs no new skew: each of those edits declines a join today through
the structural identity's schema digest. Only an edit in a child module the test does not reach (a bound in an
`actors/validate.rs`) is left for the fetch to find, and is declined as `ContentUnusable` (part 4), which is true.

**Each peer loads the parts it reads, through the same calls.**

- `ServerLocal::load(folder, &SharedContent)` holds `ServerContent` (`server.json`) and runs its rule against
  shared content (every kind's habitus fits the tick, `ActorsContent::validate_against_tick`, today in
  `server/src/main.rs` and tools/content).
- `ClientLocal::load(folder, &SharedContent)` holds `ClientContent` (`client.json`) and the client's other local
  files, and runs their rules against shared content (`ClientContent::place_block`, `ClientContent::actor_kind`, the
  UI script's source). Each type's doc says it holds the `<Noun>Content` files, since `<Noun>Content` is one file
  everywhere else.
- `content::validate_folder(folder)`: a whole compiled set, both sides and the one rule between two local files of
  one set (a client keeps no more chunks than its server lets it follow). tools/content's validate becomes this
  call; the server's start and `MorkSettings::load` use the other two. "Check" is the pump's word
  (D-P47MGYQK4IQPVQZO), so the folder is validated.
- `MorkAnnouncement::of_this_build` takes `&SharedContent` and loads nothing.
- `the_base_set_is_valid` and `every_base_habitus_fits_the_chunks_held_around_an_actor`
  (`core/src/content/mod.rs`) go: content.sh runs `validate_folder` on every set.

**Doll coverage at one stage.** Which kinds are dolls is the release manifest's to say, so coverage is judged where
the manifest is: `Manifest::kinds(&SharedContent)` resolves every kind and checks that a doll has its entry and a
mob none. It takes the whole shared content, not its parts, so its caller cannot hand it parts the one load did
not judge; `Manifest::resolve` then stops checking that the asset pack is listed. mork-assets fetch and the
client's content load (`kind_files`, which builds on `kinds`) both call it, so a fetch fails where a load would.

**A role map is validated once, by its type.** `RoleMap`'s fields become private and it deserializes through
`serde(try_from)` its validation, the shape D-P47MGYQK4IQPVQZO gives a typed value; `kind_files`' and
`read_clips`' calls go, since no unvalidated `RoleMap` can exist.

**No net heap: settled from the code.** The records agree: D-VJ4AJBXXRDPTBKNA's Decision ("a load may use
transient heap only if all of it is freed before the load returns") and its Consequences ("no net heap growth
across each fill") say one thing. What is missing is a test of the whole load: `Rigs::load` is held to it
(`core/tests/actor_table.rs#loading_the_kinds_leaves_the_heap_as_it_found_it`), while the C API call around it
computes the identity and the kinds' files on the heap and keeps its record (`Held`) inside `Actors`, in the
process block. So the rule stands as written: a content load leaves no net heap; parse trees, file texts and file
lists are freed before it returns, and what it made is in the content block or in the core's fixed record of it.
Task 3 added the test through the C API: footprint, load and release under the counting allocator, net zero, with
and without the kinds (`server/tests/allocation.rs#a_content_footprint_fill_and_release_each_leave_no_net_heap`).

### 2. Asset packs: a sorted set of digests

`assets.json` becomes a keyed map, an asset pack's name to its digest, beside the release and the manifest's
digest:

```json
{ "release": "v0.16.0", "manifest": "<sha256>",
  "asset_packs": { "skelly.bestiary": "<sha256>", "skelly.body": "<sha256>" } }
```

- A JSON object has no order, and `BTreeMap<String, String>` reads it sorted, so a reorder in the source cannot
  reach the identity; the asset packs follow D-KXNRJ3JUHPPXMNEZ's keyed maps like every other entry.
- The digest is the archive's SHA-256, the one the pin already names and mork-assets already verifies
  (`tools/assets/src/cache.rs#Cache::ensure`). Hashing the unpacked files in the core instead would make the
  server hold the asset packs and make every load slower, to learn what the pinned digest already says.
- The manifest's digest is in too: a kind's model resolves through the release manifest (D-KRHM3ETE3FE6CWUA), and
  the stamp mork-assets writes already holds it, so the load compares the whole of what the asset folder must be
  in one comparison.
- Each digest is validated by `content::validate_sha256(what, text)` (64 lowercase hex digits, D-P47MGYQK4IQPVQZO's
  shape). D-P47MGYQK4IQPVQZO, as amended by release-text, says a tool calls content's check rather than copy its
  rule: `tools/assets/src/pin.rs` calls it for the pin's digests in place of `is_lower_hex(…, 64)`. The pin's
  commit check, which no content value shares, keeps the pin's own.
- The digests and the names feed the full identity only, nothing of the art structural (decided below, "Asset
  packs count as tuning"); `assets.rs` left `STRUCTURAL_SOURCES` in task 2.
- `content/shared/assets.libsonnet` imports the pin (`assets/skelly-release.json`) and takes the release's tag, the
  manifest's digest and each wanted asset pack's digest from it (decided below), so each is written once.
  `Pin::agrees_with` compares digests as well as names, as the check of a compiled set against the pin.
- Until part 4 drops them, the announcement lists the names in sorted order, as the map gives them.
- The content load learns what the asset folder holds from the stamp mork-assets writes beside the unpacked asset
  packs. The stamp's format is in the core, `core/src/actors/stamp.rs` (`Stamp`, `STAMP_FILE`), so the tool that
  writes it (`tools/assets/src/unpack.rs#stamp_of`) and the core that reads it share one definition.

As built (task 2): `AssetsContent` is `{ release, manifest, asset_packs: BTreeMap<String, String> }`, compiled from
the pin, `impl Identified` only. The content footprint and load (`capi/src/actors.rs#kind_files`) read the stamp and
hold the folder to `assets.json` by `Stamp::validate_against_assets` before the manifest is read; a wanted pack
missing, one at another digest or another manifest fails them as `BadContent`, the `why` naming the pack and its
digest. Task 3 named the decline those failures become (`AssetPackMissing`, the content calls' out `MorkDecline`)
and built the null asset folder below; task 5 sends the decline.
A server of other asset packs now differs in the full digest only, so it is a `FullContent` decline until task 5
retires it.

**Asset packs come with the install** (asset-source, owner, 2026-12-09: own-install, "KISS for now"). The player's
install holds the asset packs, unpacked by mork-assets as today; nothing in this slice downloads one, and a server
never sends one, so what a server sends stays JSON (D-KLDRXVXUNT5YLWRL). A server's content that wants an asset pack
the install lacks, or holds at another digest, is declined with `AssetPackMissing`, whose text tells the player to
install the game's art again or ask the server's host which version it runs. The owner expects a later feature to
streamline getting the art; it is not designed here.

**The asset folder rule.** A null `assets_dir` is the client stating it draws no actors: the headless client, and a
backend without actor shaders (D3D11, B-6AIAUXWVSCGRCF5S). Its load holds everything but the kinds, and it joins
any server; the server stays authoritative over actors it does not draw. A folder that is given is held to the
content: a wanted pack that is missing, or unpacked at another digest, or another manifest, fails the load with
`AssetPackMissing` (part 4), and the load's `why` names the pack and its digest. The C client passes null when the
default `assets` folder does not exist and prints today's "actors: left out" line; a folder given with `--assets`
that does not exist fails the start. So a bundled client with no `assets` folder plays without actors, as today,
and one with half of the art is told which asset pack is missing or different.

Both are broken installs, and they are treated apart on purpose. A client with no asset folder keeps today's
behaviour (D-6APLHSJFZUOZ2F3A's last Consequence): it is also what the headless client and a backend without actor
shaders are, and the core cannot tell those from a bundle that lost its folder, so declining it would decline them.
A client with a folder has said it draws actors, and it cannot draw the server's kinds with part of their art, so
it is told which asset pack it lacks instead of joining to draw them wrong or fail mid-session.

### 3. The content block's remainder

The content block holds everything the client's loaded content becomes (D-VJ4AJBXXRDPTBKNA):

| Into the block | From | Leaves |
|---|---|---|
| the palette, `MorkBlockTable` | `blocks.json` | `MorkConfig::blocks`, `MorkSettings::blocks` |
| block colours by id | `blocks.json` | `MorkViewSettings::block_colours` |
| worldgen, `MorkWorldgen` | `worldgen.json` resolved against blocks | `MorkConfig::worldgen`, `MorkSettings::worldgen` |
| every kind's habitus and the player's kind, `MorkHabitusTable` | `actors.json` | `MorkConfig::habitus`, `MorkSettings::habitus` |
| the kinds (rigs, clips, meshes), as now | assets and `dolls.json` | nothing |
| the content identity | the one load | `MorkConfig::local`, `MorkSettings::local`, `link.local` |
| the client's references resolved against it: the block it places, its crowd's kind | `client.json` names, resolved | `MorkSettings::place_block`, `MorkSettings::actor_kind` |

- Every item but the kinds is fixed-size (`MORK_BLOCK_KINDS`, `MORK_MAX_ACTOR_KINDS`), so the footprint grows by a
  constant before the measured kinds.
- The client reads it through `mork_core_content(core)`, a borrowed `const MorkContent *` that is null while
  nothing is held and valid until the content is released, as `mork_core_view` is valid until the next pump.
  "Content" names the held record, since "view" is kept for the snapshot (D-WBK5FRXWG7ZVCJJW).
- A session needs held content of the identity its server announced, actors or none: its world reads the palette
  and worldgen from the block (`CoreApi::begin_session`), so `session_footprint` without held content is
  `BadState` and with other content `OtherContent`, as it is today with actors. Releasing the content block while
  any session is open or ending is `BadState`, no longer only one with actors, and so is releasing it while the view
  shows `Connecting` or `Closing`, as a connect the net task may not have taken yet reads the held identity
  (task 3, `mork_core_content_release`'s doc). `mork_core_connect` with no content held is
  `BadState`: the net task judges the announcement against the held identity, which the API thread sets. Both
  rules rest on that read alone, and task 5, which ends it, drops them (part 4, the fetch).
- A load with a null `assets_dir` holds everything but the kinds (part 2's rule), and a session spec with actors is
  then `BadState`; the C client chooses the argument it passes in `actors_scene_assets`
  (`client/src/actors_scene.c`).
- The footprint is judged against `client.json`'s `content_block_budget_kib`, set within D-CBCY4M2MH23FPM7A's
  memory budget: a server's content can name more and larger kinds than the client's own.
- **The footprint and the load say whether to decline.** `mork_core_content_footprint` and `_content_load` gain an
  out `MorkDecline`, set when the failure is a reason to decline the join at hand and `MorkDecline_None`
  otherwise; the C client hands it unread to `mork_core_decline_join` (part 4) and never reads the `why`, which it
  only logs. The core sets:

  | Failure | `MorkDecline` |
  |---|---|
  | a wanted asset pack missing or at another digest, or another manifest, in the given asset folder | `AssetPackMissing` |
  | the client's local content does not fit the shared content: its build block or crowd kind not in it | `ContentUnusable` |
  | the shared content asks of the asset packs it pins what they do not hold: a model not in the release or in another asset pack, a `dolls.json` that does not cover the release's dolls, a doll's motions file or clip they have not, a clip of another kind than its role plays, gaits out of speed order, an eye height off the doll's standing eye (`LoadError::Unusable`) | `ContentUnusable` |
  | the footprint over `content_block_budget_kib` | `ContentUnusable` |
  | the client's own folder unreadable or malformed, shared content that breaks its own rules, the asset folder's manifest or files unreadable or malformed, a model the manifest lists as both a mob and a doll (`LoadError::Broken`), the cache entry gone or no longer its key, an argument wrong | `None` |

  The rows follow whose fault a failure is (`LoadError::Broken` and `::Unusable`, `core/src/actors/rig.rs`; task 3).

  `None` failures are not the server's doing; the client ends the connection with the load's failure text, and a
  retry fetches again.
- The server's memory is its own block (D-NQZOY45L24TQMRQ7); it builds its options from `SharedContent` as above.

As built (task 3), the C client loads its block from its own `--content` folder before it connects
(`client/src/launch.c#host_load_content`), and the net task judges the announcement against the held identity:
`mork_core_connect` queues a reference to it in `Command::Connect` (`capi/src/state.rs#CoreApi::connect`), which the
net task copies when it takes the command (`core/src/net/client.rs#drive`). Task 4 keeps that order, loading by
identity from the cache; task 5 moves the load after the announcement.

### 4. The client's content cache and the join's content stage

Two tasks: the cache (task 4, content-cache) and the fetch (task 5, content-fetch). After the first a client still
plays only its own content, now loaded through the cache; the second lets it take a server's.

#### The cache

**What and where.** An entry is one file, the payload of part 1, named by the content's full digest and the protocol
digest it is laid out for: `<cache>/content/<owner>/<full digest hex>.<protocol digest hex>`. The owner is the
server's key fingerprint for content a server sent, and `install` for the client's own. The fingerprint is written as
its 32 bytes in 64 lowercase hex digits with no separator, as a digest is everywhere else in a cache path:
`Fingerprint::text` is the form for reading, eight groups with spaces, and spaces stay out of paths. A fingerprint
comes from a TLS handshake in which the server proved its key (D-PGXHPDFUMPM7NPDX), so no server can claim another's
folder. The protocol digest in the name keeps two builds on one cache from reading each other's layout; an old build's
entries age out under the bound. It sits beside mork-assets' `<cache>/<sha256>/<file>` under the same root, whose
names are all 64 hex digits, so `content` collides with none.

**Each server's content is kept apart** (content-reach, owner, 2026-12-09: per-server). An entry a server sent is
read only for a join to that server; the `install` entries are read for any join. So a server can change what a
player sees on that server alone, which it decides anyway, and the content identity, a 64-bit FNV-1a fold
(D-SVTMN53MHEW7BS6X), stays a check between honest peers and is never taken as proof across servers. The cost is
that servers of the same non-base content each send it once; task 5 measures the bytes of a fetch.

The separation holds for loaded content as well as for files: an equal identity is not enough to reuse what is
held. The core's held record (`capi/src/actors.rs#Held`) keeps the content's **origin**, `install` or the server
fingerprint whose entry it was loaded from, set by the load from the entry it read. Held content serves a join only
when its identity is the announced one and its origin is `install` or the announcing server's fingerprint; otherwise
the client releases it and loads the announcing server's entry, though the identities are equal.

**The cache folder.** `MorkConfig` gains `cache_dir`, read once at init, which the client fills from `--cache` or from
`mork_core_cache_folder(out, capacity)`, the counterpart of `mork_core_player_folder`, as it fills `player_dir`
(D-GFA2WEPZTFD5MWA7: a path the contract states is the core's, written whole into a buffer the caller lends).
`core/src/folders.rs#cache_folder` gains a Windows branch, `%LOCALAPPDATA%\mork`, tested beside
`the_player_folder_is_under_appdata`; today it reads only `XDG_CACHE_HOME` and `HOME`, which a Windows client usually
lacks. A client with no cache folder and no `--cache` fails to start, as one with no player folder does
(`client/src/launch.c`: "give one with --cache").

**Keyed by the full digest.** The cache holds content to run, and the handshake requires the full digest to match,
so the full digest is the key. The structural identity still keys what a world's stored data depends on: the save
(slice 11), and a client's cache of a world's data is checked against it (decided below).

**Placed by one rename, verified at every load.** Each placing writes its own temporary file beside the name,
`<name>.partial-<process id>-<n>`, where `n` is a per-process counter, created exclusively (`create_new`; a name
that exists is skipped for the next `n`), so no two writers, in one process or in two, ever share one. The writer
writes the payload, closes the file and renames it onto the name; on any failure it removes its own temporary
file and no other. A rename of one file is atomic on Linux and on Windows (std's rename replaces the target, and
std opens files sharing delete), so the cache needs no lock, and a reader sees an old whole entry, a new whole one,
or none. Two placings of one key may write different bytes: the identity is of the parsed values, while the payload
keeps each file's text (`core/src/identity.rs#MorkContentIdentity::of`, `core/src/content/shared.rs#SharedContent`),
so two independently verified payloads of one key may replace each other, and either is a valid entry.
The build tools' placing (`tools/support/src/placing.rs`, D-6APLHSJFZUOZ2F3A) is for folders and stays theirs.
Only a payload the one load verified as its key is placed. A load by identity first takes the entry's size from
its metadata and refuses one past `MAX_SHARED_CONTENT_BYTES` before allocating, then reads at most that many bytes
plus one (a file that grew since is refused too), runs the one load and compares; an entry that is too large or no
longer loads as its key is removed. The cache refuses (malformed input) what does not verify, and never keeps it.

**Bounded.** The number of entries is `client.json`'s `content_cache_entries`, held to a mechanism bound with a
floor of 4. Recency is the entry's modification time, set at every load. The bound is enforced at placing, after the
rename, by one scan of `<cache>/content/`:

- **What counts.** Entries, of any owner or protocol, count toward the bound. Partial files do not: one younger than
  an hour belongs to a write under way (a write takes milliseconds) and is left; an older one is a crash's leftover
  and is removed. A writer holds at most one partial file at a time and removes its own on failure, so while no
  process has crashed the young ones are at most the placings under way, each bounded by `MAX_SHARED_CONTENT_BYTES`.
  A process that dies mid-write leaves its partial behind, young for up to an hour; that is the one exception to the
  bound: up to one partial of at most `MAX_SHARED_CONTENT_BYTES` per crash in the last hour, each removed by the
  first scan after it turns an hour old. Enforcing a tighter bound would need a lock or a liveness check of the
  writing process, which a crash-only leftover does not warrant. Shown by a test that leaves partials of killed
  writers, young and old, and checks that a placing keeps the young, removes the old and still bounds the entries.
- **Strict alone, eventual together.** A placing with no other at work, that reads every folder and removes what
  it means to, leaves at most `content_cache_entries` entries. Placings that overlap each prune what their scan saw, so together they may leave up to one entry over
  the bound for each other placing under way; the next placing alone brings the count back. No lock is taken for
  this: the excess is bounded by the placings under way and lasts until the next one.
- **Bounded bookkeeping.** The scan keeps the newest `content_cache_entries` entries it has met in a fixed heap
  ordered by modification time; an entry that falls out of it, being older than all kept, is removed at once. Its
  memory is that heap and one path, however many owners and files the folder holds, and it is freed before the
  placing returns.
- **Owner folders.** An owner's folder the scan leaves empty is removed, so servers joined once leave no folders
  behind.
- **A removal that fails** (a file another program holds open on Windows, a folder made read-only) leaves that file,
  writes the path and the system's error to the client's log, and does not fail the placing: the entry just placed
  is whole and verified, and the next placing tries again. A folder or file the scan cannot read is noted the same
  way and passed over. The notes are bounded: once they are full, the scan stops where it is, the placing says the
  tidy was cut short, and the folders not yet read keep what they hold (`core/src/content/cache.rs#prune`). The
  cache can then stay over its bound by files the system will not let the client remove or read, and by what a scan
  cut short did not reach; the next placing tries again.

An entry another process holds may be removed: a loaded block reads no file, so that costs a later fetch, not a
fault.

**Seeded from the client's own folder.** At start the client places its own `--content` folder through one call,
`mork_core_content_seed(core, content_dir, out_identity)` (named for what it does, as `mork_core_cache_folder` is
the folder's name): it loads the folder through the one load and
places the payload as an `install` entry, replacing an entry of that identity (the folder is the player's own
install), and returns the identity. A fresh client joining a base-content server, and single-player
(D-B55FU43Y54ZJ5EEM: the same install on loopback), then fetch nothing. A seed that cannot read the folder fails as
the content does today; one that cannot write the cache (no room, no permission) fails the start with
`StartFailure::CacheUnusable`, whose plain text in `start_failures.json` says the game could not use its cache folder
and that its output says which and why, and the client's log holds the folder and the system's error.

**Loaded one way.** The content block is always loaded by identity: `mork_core_content_footprint` and `_content_load`
take the core, an identity, the client's own content folder (for its local files) and the asset folder, and read the
shared content from the cache entry. The entry is looked up under `install` first and, while a join's content stage is
open (`AwaitingContent`, part 4's fetch), under the announcing server's fingerprint, which the core took from the
handshake; no call names an owner, so the client cannot reach one server's entry for another. The load records the
origin of the entry it read in the held record (above). One path to a loaded block, whatever filled the cache.
`client.json` and the client's other local files are read from `content_dir` alone, by both `mork_core_load_settings`
and the content load, and never from the cache.

**What a server can send is closed (D-KLDRXVXUNT5YLWRL).** A payload and an entry hold `SharedContent`'s files
only, which are JSON read with `deny_unknown_fields`. Every local file, the UI script (`ui.json` and the Luau it
names) among them, is read from the client's own folder, whatever a server sent. A server-sent model is two plain
file names (`KindModel`), so content cannot point the client outside its asset folder. A test holds this.

#### The fetch and the content stage

**The join gains a content stage** (D-HH3NYQT5LVTDT3SP amended). After Announce, the client judges the protocol
digest and the worldgen version as today. Content is then not judged equal or not: the client gets the server's.

1. The cache holds an entry of the announced full digest, of this server or the install: the net thread verifies
   it through the one load (a bad entry is removed, and step 2 follows), and goes to 3.
2. It does not: the client sends `ContentWant`; the server answers with one `SharedContent` message: a fixed body
   holding the payload's length, then the payload, bounded by `Tag::trailing_len` to `MAX_SHARED_CONTENT_BYTES` as
   `ChunkState` is to its bound, and read in place. No file name comes off the wire, and a new shared file is sent
   by construction. The net thread buffers it in the join's scratch, verifies it through the one load, and places
   it under the server's fingerprint. A payload that does not load in this build is declined with
   `ContentUnusable`; one that loads as another identity than announced with `ContentMismatch`. Either way nothing
   is placed. A placing that fails for the cache's own sake (no room, no permission) ends the join as
   `MorkFailure::Cache`, not a decline: the server is not at fault. One `ContentWant` a connection; a second is a
   protocol breach.
3. The core's view shows the state `AwaitingContent` with the announcement, and `held_content_matches`, a byte, 1
   when the held content is the announced identity from an origin this server may use (`install` or its
   fingerprint, "Each server's content is kept apart"). When it is 0, the C client releases its content block (no
   session is open), sizes and loads one for the announced identity, which reads this server's entry or the
   install's, and prepares what depends on content alone (the actors' meshes, the palette's colours). It then calls
   `mork_core_join(core)`, which sends Join and is `BadState` unless the held content matches by identity and
   origin. A load
   that fails hands its out `MorkDecline` (part 3) to `mork_core_decline_join(core, decline)`, which sends
   `Declined` with it and the detail the core kept from that load, or ends the connection without one for
   `MorkDecline_None`. The detail sent is made in the core from what the load refused, apart from its `why`: the
   `why` names the client's own folders and files and goes to the client's log only, while the detail names the
   pack and its digests, or the content file and the value refused, by their names in the content, never a path
   of the client's (B-OJRN6UC4H47BCUOS). A wanted asset pack that the
   given asset folder lacks, or holds at another digest, is such a failure: the load sets `AssetPackMissing`
   (part 2's rule, as task 3 built it), and the join is declined with it; nothing is fetched.
4. Only then does the server ask the sim for a seat, so a client fetching content holds no seat, as a client that
   declines holds none today.
5. On `Welcome` the view shows `Connected`, and the session is made as today: `mork_core_session_footprint` and
   `mork_core_session_begin`, which needs `Connected` and builds the replica from `Welcome`'s terrain seed
   (`capi/src/state.rs#CoreApi::begin_session`). Content and what depends on it alone are prepared before Join; the
   session, its block and the world in it only after Welcome.

A disconnect during `AwaitingContent` gives up the join as one during `Connecting` does (the view shows `Closing`,
then `Closed`); the held content stays held, and a later connect starts the content stage again.

**What each new failure tells the player and the log** (D-WKXBE4UQWRSC7MZS). The screen gets the plain text, the
log the detail. Declines carry their detail through task/decline-detail's one mechanism (U-AOFUG2QT6VNTECGN, which
makes every decline log on both sides what differed); task 5 builds on it and adds no logging path of its own, and
the cache failures below use the same mechanism on the client's side. The C client never composes a decline's
detail: it passes the load's `MorkDecline`, and the core sends the detail it kept. Tests read each decline's detail
in the server's log and the client's, and check that the server's log holds none of the client's paths.

| Failure | On screen | In the log |
|---|---|---|
| `ContentUnusable`, a payload that does not load in this build | `declines.json`'s `content_unusable` | the one load's error: the file and the value it refused |
| `ContentMismatch` | `declines.json`'s new `content_mismatch`: the server sent other content than it announced; try again, or tell the server's host | the announced identity and the sent one |
| `AssetPackMissing` | `declines.json`'s `asset_pack_missing` | the load's `why`: the pack, the digest wanted and the one found |
| the cache cannot be written or read during a join | the base UI's own stage for `MorkFailure_Cache`, as it has one for the known servers file: the game could not use its cache folder; its output says which | the folder or file and the system's error |
| the cache cannot be written at start | `start_failures.json`'s `cache_unusable` | the folder and the system's error |
| a cache file that could not be removed | nothing: play goes on | the path and the system's error |

The scenario tests read the log for each of these, not only the code and the `why`.

**Connect needs no content.** The net task no longer reads the held identity, so `mork_core_connect` with no
content held is no longer `BadState`, and `mork_core_content_release` no longer refuses while the view shows
`Connecting` or `Closing`: both rules (part 3) guarded that read. The two session guards stay: release is `BadState`
while a session is open or `Ending`, and a session needs held content of the announced identity. The C client
prepares content-bound state once the content is held, in `AwaitingContent`, and opens its world in the session
after Welcome, not at start.

**The fetch's bytes on the client (D-VJ4AJBXXRDPTBKNA).** The payload is held in the join's scratch on the net
thread, which already reads and writes the pins, bounded by `MAX_SHARED_CONTENT_BYTES`; the one load's parse is the
transient heap of a load; all of it is freed before `Join` is sent. An allocation test covers a join with a fetch.

**The server.** It reads its shared files once at start through `SharedContent::load`, as today
(`server/src/main.rs#options`), and keeps the payload in its block (`server/src/block.rs#Shared`) to send
(D-NQZOY45L24TQMRQ7: a size known at start), handed to it beside `ServerOptions`, which stays `Copy`. It writes
the payload to the stream from the block after the message's fixed body, not through a per-connection copy, so
serving content allocates nothing past what a connection already does.

**The server's patience.** `server.json` gains `content_patience_ms`, from Announce to `Join` or `Declined`,
within 1 000 to 120 000 ms: long enough for a fetch at the bandwidth budget and a client's load, short enough that a
client that never joins frees its place. `join_patience_ms` stays what its doc says, from asking for a seat to the
sim's answer. Today nothing bounds that wait but QUIC's idle timeout, which a client that keeps the connection
alive never trips. `server.json`'s `capacity` also gains `joins_in_flight`, how many connections may be joining at
once (each may ask for the content), named and bounded as its other capacities are (`capacity.pending_joins` stays
the joins waiting for the next tick, which come after); the server accepts no further connection until one of those
is admitted, declined or given up, and a waiting client sees its own connect time out. As built, a place is held
from the connection's arrival, and the content patience bounds the hello too (D-KYR4DJWGXA6T6D4N).

**Declines.** `Decline::StructuralContent` and `Decline::FullContent` are retired: a client no longer declines
content for differing, it takes the server's, and schema skew is now a `ProtocolDigest`. Their numbers stay unused,
as codes are appended and never renumbered; `ContentMismatch` is appended, with its text in `declines.json`, as
task 3 appended `AssetPackMissing` and `ContentUnusable` with theirs; `MorkDecline` and `declines.json` lose the two
retired entries. With gaps in the codes, `Decline::index` computes what its doc already says, a reason's place in
`all()`, not `self as usize - 1`, for the server's counts (`server/src/stats.rs#sessions_declined`). The client's
texts are already indexed by code (`capi/src/settings.rs#MorkSettings::from_content`); `MORK_DECLINE_TEXTS` becomes
the highest code plus one in place of `Decline::all().len() + 1`, retired codes keep empty slots, and a test holds
that every live code has a text and every retired one none.

**The announcement sheds what the content now says.** `MorkAnnouncement::disagreement` judges the protocol and the
worldgen version only, and `of_this_core` loses its content argument. `asset_packs` and `block_kinds` leave the
announcement: once the client holds the server's content they restate `assets.json` and the palette, and
`core/src/session.rs#Session::init`'s check of the palette against `block_kinds`, and the session's `kinds`, read
the held content instead. `MORK_MAX_ASSET_PACKS` and `MORK_ASSET_PACK_NAME_BYTES` go with the field, and the C
client's log of the announcement (`client/src/visit.c`) names the build and the full digest. The ALPN's
pinned start (the tag, the build id and the protocol digest) does not move.

### 5. Scenario tests

In `server/tests/scenarios/` (a new `cache.rs` beside `handshake.rs`), each against a real server:

- **Fetch:** a client with an empty cache fetches the server's content, holds it, and joins; a second client of
  the same cache joins without a fetch (the server counts the content it sent).
- **Refetch:** a client whose cache entry was changed on disk finds it at verification, removes it, fetches it
  again and joins.
- **Another server's content:** a client seeded from the base set joins a server of the `skewed` set, fetches it,
  and plays on the server's palette (held identity, the block table in `mork_core_content`).
- **Seeded:** a client seeded from the base set joins a base server with no fetch.
- **Per server:** a client that fetched and holds the `skewed` set from one server leaves it and, without a restart,
  connects to a second server of the same set: `held_content_matches` is 0, it releases and fetches again, though the
  identity is held and cached, and joins; the cache then holds an entry under each server's fingerprint.
- **Per server, a forged identity:** a second server announcing the identity the client holds from the first
  (`start_server_announcing`), as a forged digest would, while sending its own content: the client does not reuse
  what it holds, fetches, and declines with `ContentMismatch`.
- **Refusal:** a server announcing an identity its payload does not have (`start_server_announcing` with a changed
  full digest) is declined with `ContentMismatch`, the cache gains no entry, and the client's log holds both
  identities.
- **Unusable:** a payload that does not load in the client's build (a scripted server sending a value past a bound)
  is declined with `ContentUnusable`, the cache gains no entry, and the client's log names the file and the value.
- **Missing asset pack:** a client whose given asset folder lacks a pack the server's content wants declines with
  `AssetPackMissing` and fetches no asset pack; the test reads the decline code and the client's log, which names
  the pack and both digests.
- **Cache unusable:** a client whose cache folder cannot be written fetches, fails the join as `MorkFailure_Cache`,
  sends no decline, and its log names the folder and the system's error.
- **Leaving while the content stage waits:** a disconnect in `AwaitingContent` ends in `Closed` with the content
  still held; the content can then be released (`Closing` and `Closed` with no session), and a second connect
  fetches nothing and joins.
- **No asset folder:** a client loading with a null `assets_dir` joins and holds no kinds.
- **Closed fetch (D-KLDRXVXUNT5YLWRL):** a server whose folder has another `ui.json`, UI script and `client.json`
  sends none of them; the client's held local content and UI script are its own folder's.
- **A client that never joins** after Announce is let go after `content_patience_ms`, and its place is freed.
- **A second `ContentWant`** on one connection ends it as a protocol breach.
- **A payload past the bound** is refused by `trailing_len` and ends the connection.
- **A full server while another fetches:** with every seat taken but one, a fetching client holds no seat, and a
  third client that joins first takes the last.
- **Two clients place one entry** at once; both join, and the cache holds one whole entry.
- **Allocation:** no net heap across a join with a fetch on the client (D-VJ4AJBXXRDPTBKNA), and no allocation in
  the server's steady state while it serves content (D-PSG42SGCEEZ762OS, `server/tests/allocation.rs`).

Core and C API tests, in their tasks:

- **Reordering changes no identity:** two `assets.json` texts listing the same asset packs in different orders
  parse to equal identities.
- **The eviction bound:** placing past `content_cache_entries` removes the oldest by modification time, of any
  owner, leaves a young partial file and removes an old one, removes an owner's folder it emptied, and a load
  refreshes an entry's time.
- **At capacity, together:** placings started together into a full cache, from threads of one process and from two
  processes, each leave a whole entry of their own key; the count is within the bound plus the placings that
  overlapped, and one more placing alone brings it to the bound.
- **Many partial files:** a cache holding more young partial files than its bound keeps them and still holds the
  entries to the bound; old ones are removed.
- **An oversized entry** (past `MAX_SHARED_CONTENT_BYTES` on disk) is refused and removed by its size, without being
  read whole.
- **A removal that fails** (a read-only owner folder): the placing succeeds, and the log names the file.
- **Temporary files:** two placings of one key in one process use two temporary files, and a failed placing leaves
  no temporary file of its own and touches no other's.
- **Owners kept apart:** an entry placed under one server's fingerprint is not found for another server, and an
  `install` entry is found for any.
- **The cache folder on Windows:** `%LOCALAPPDATA%\mork`, beside `the_player_folder_is_under_appdata`.
- **C API:** a content load leaves no net heap; release is `BadState` while any session is open (task 3) and
  throughout `Ending` (task 5); connect with no content held is accepted, and release during `Connecting` and during
  `Closing` with no session is not refused (task 5); a join before the announced content is held, or with content
  of the announced identity from another server's entry, is `BadState`; each failure of part 3's table sets its
  `MorkDecline` (task 3); a seed into an unwritable cache fails with the start failure's code.

### 6. Splitting

PLAN.md: 1 one-load, 2 asset-packs, 3 content-block, 4 content-cache, 5 content-fetch, in that order. 2 runs before
3, as both rewrite `capi/src/actors.rs`'s load (the stamp check; the whole held record). Each is shippable alone and
leaves main a game two players can play. 1 to 3 are merged; the owner answered the calls 4 and 5 waited on
(2026-12-09), so no task waits on the owner.

## Alternatives considered

- **Leave the palette in `MorkConfig` and add only the cache.** A client could then hold one content per process;
  joining a server of other content would need a restart, against D-VJ4AJBXXRDPTBKNA's reason for a content block.
- **Register the shared files with a link-time list** (`inventory`, `linkme`) to enumerate every `Identified`. A
  third-party mechanism for what one struct and one source test do, in the way D-SVTMN53MHEW7BS6X already checks.
- **A folder per entry, sent as named files (`ContentFile` … `ContentDone`) and placed by the build tools' placing
  rule** (the first draft). Three formats of one thing, each with its own bounds and failure cases (a name outside
  the set, a duplicate, a missing file, an early end), a lock file per digest that the bound never removes, and
  `placing` moved into the core for its first use on Windows. One payload and one rename need none of it.
- **Keep one `feed_structural` on every `Identified`.** Then `assets.rs` keeps an empty feed and `dolls.rs` a
  structural source with nothing structural, and an edit to clip selection's schema refuses every world.
- **Probe, then connect:** a first connection fetches the announcement and content, a second joins. No new state
  mid-join, but two handshakes, two trust judgements and a window in which the server can change.
- **Push the content with the announcement.** Costs every cached client the bytes; the want is one round trip.
- **Load the block from a folder or from the cache.** Two paths to one block; seeding the cache keeps one.
- **Key the cache by the structural identity** (D-2SMYAVH65PNJUJ37 as written): one entry per structure, so two
  servers that tune differently overwrite each other's entry, and the entry still needs the full digest to join.
- **Hash the unpacked asset files in the core.** The server would need the asset packs, and every load would hash
  megabytes the pin has already verified by digest.

## Risks & open questions

- **The identity is a 64-bit FNV-1a fold, not collision resistant** (D-SVTMN53MHEW7BS6X): a server can forge a
  chosen digest in at most about 2^32 work, as FNV-1a is invertible step by step. Per-server (the owner's answer)
  takes the shared store away instead of defending it, so this slice needs no other digest: the content identity
  stays a check between honest peers, not proof against a hostile one. Anything that later treats a digest as
  proof across origins (third-party packs, a shared cache, a mod listing) must first replace it, for which SHA-256
  by `ring`, which the core already links for key fingerprints, is at hand; the cache's layout would not change.
  The cache's decision record and `core/src/identity.rs`'s doc say so.
- **`client.json` names the block the player places** by key. A server whose content lacks it makes the client's
  content unusable there (`ContentUnusable`) until the spawn kit (slice 10) gives the build block to the server.
- **The C client's start moves**: content is loaded after the announcement, not before connecting
  (`client/src/visit.c`, `client/src/window_main.c`, `client/src/launch.c`). The first frames of a join wait on a
  fetch and a load; task 5 measures join time, cached and not, on the reference machine.
- **A fetched entry is parsed three times**: at verification, at footprint and at load. Task 5 measures it; if it
  shows in join time, footprint and load can share one parse in a later task.
- **The cache on Windows:** the rename is std's and the cross-build and Windows CI job cover the build; a real
  Windows run is B-62X67LUUJ2HQHUJN's.
- **Header churn:** `MorkConfig`, `MorkSettings`, `MorkAnnouncement` and the content calls change shape, so
  `MORK_API_DIGEST` moves in tasks 3, 4 and 5; the C client and the scripted client in
  `server/tests/support/mod.rs` change with it.

## Decided in the design

The reviews found four of the first draft's calls settled by records the owner already made, or by plain
engineering; they are decided here. The owner may still overrule any of them.

- **`dolls.json` is peer-shared tunable content**: loaded by the one load, covered by the full digest, sent with
  the kinds. A client's own file cannot cover kinds a server names. D-BRIC4XEFD4VCJ7SO already rules the direction
  ("before any authoritative server posing consumes it … it must be peer-shared") and permits Local only "while it
  is client-only presentation", which ends here. It is `Identified` but not `Structural` (part 1), so tuning clip
  selection refuses no save.
- **The digests in content are compiled from the pin**: `content/shared/assets.libsonnet` imports
  `assets/skelly-release.json` and takes the release's tag, the manifest's digest and each asset pack's digest
  from it, so each is written once (PILLARS, zero drift). `Pin::agrees_with` stays, comparing digests too, as the
  check of a compiled set against the pin (a mod's set, a stale folder).
- **Asset packs count as tuning**: a new art release never refuses a saved world, and a client still needs the same
  art as its server's content names to draw characters there. This follows the owner's rule that only what a
  world's stored data or generation depends on is structural (D-2SMYAVH65PNJUJ37): the server holds no asset
  packs, so nothing it stores or generates can depend on them, and a creature's model is already tuning
  (D-X2RP3UPR2HQ62XAI). D-2SMYAVH65PNJUJ37's sentence that "the pack names stand in for them in the structural
  identity" was a recorder's interim note from the handshake slice, not the owner's ruling, and is corrected as a
  record fix. `assets.rs` is `Identified`, not `Structural`.
- **The content cache is keyed by the full digest**, as the milestone's plan ("keyed by digest") has it. A cache of
  content to run is addressed by what the join asks for, and the join asks for the full digest. D-2SMYAVH65PNJUJ37's
  "caches" are caches of a world's data (D-X64KZJS6PXJEYSZI's client chunk cache), which stay checked against the
  structural identity; the record is reworded to say so.

## The owner's answers

On the sheet `drive-calls/2026-12-09-cache.ask.json`, answered 2026-12-09. Each call is named by its id there.

- **asset-source: own-install.** A missing asset pack comes from the player's own install: the game ships with
  its art, and a server's content that wants an asset pack the install lacks, or has in another version, is
  declined with `AssetPackMissing`, naming the pack (part 2, "Asset packs come with the install"; part 4's step 3).
  A client with no asset folder joins and draws no characters, as before. The owner: "we'll likely add a feature
  at some point to streamline all of this, but KISS for now". This milestone has only the base art, so a missing
  pack is a broken install; the question returns with third-party art in the moddable milestone.
- **content-reach: per-server.** Each server's content is cached separately: an entry a server sent is read only
  for joins to that server, and the install's own entries for any (part 4, "Each server's content is kept
  apart"). It removes the shared store instead of defending it, as the owner's rule on scripts removes pushed code
  (D-KLDRXVXUNT5YLWRL), so the content identity needs no cryptographic replacement in this slice (Risks).

## Proposed amendments

Each is made by the lead on main as its task lands.

- **D-2SMYAVH65PNJUJ37** (task 1, then 2 and 4): whether a file is shared is the `Identified` or `Local` trait, and
  whether it is structural the `Structural` trait; shared files are loaded and identified only through the one
  load; its ref `core/src/identity.rs#Identified` moves to `core/src/content/mod.rs#Identified`. The cache
  sentence becomes (task 4): "Saves are keyed by the structural identity, and a client's cache of a world's data
  (D-X64KZJS6PXJEYSZI's chunk cache) is checked against it. The content cache holds content to run and is keyed by
  the full digest." As a record fix, not an amendment of the owner's ruling (task 2): "the pack names stand in for
  them in the structural identity" becomes "asset packs are tuning: their digests feed the full digest only".
- **D-SVTMN53MHEW7BS6X** (tasks 1 and 2): its source test keys on `impl Structural for`; its listed sources change:
  `identity.rs` feeds `SharedContent` whole, `dolls.rs` never enters (it is not `Structural`), and `assets.rs`
  leaves (asset packs count as tuning).
- **D-BRIC4XEFD4VCJ7SO** (task 1): `dolls.json` is peer-shared tunable content (decided above); "Doll selection may
  be Local only while it is client-only presentation" ends; its ref `core/src/content/mod.rs#Local` becomes
  `core/src/content/shared.rs#SharedContent`.
- **D-KRHM3ETE3FE6CWUA** (task 1): fetch and load resolve through `Manifest::kinds(&SharedContent)`, which judges
  doll coverage for both; `resolve` no longer checks the listed packs.
- **D-KXNRJ3JUHPPXMNEZ** (task 2): the Consequence on `assets.json` becomes a fact: the asset packs are a keyed map,
  each to its digest, beside the manifest's digest.
- **D-VJ4AJBXXRDPTBKNA** (task 3, then 4 and 5): the content block holds the palette and its colours, worldgen,
  every kind's habitus, the kinds, the identity and the client's references resolved against them; `MorkConfig`
  carries no content; releasing it while any session is open is an error; the footprint and load name the decline;
  it is loaded from the cache by identity (task 4); a fetch's bytes are the join's transient scratch on the net
  thread, and the release contract loses its `Connecting` and `Closing` clause, as `Command::Connect` no longer
  borrows the held identity; held content records its origin and serves a join only from `install` or the
  announcing server (task 5); the no-net-heap rule is held by a test of the whole load through the C API.
- **D-6APLHSJFZUOZ2F3A** (task 3): its last Consequence becomes: the client's own "no unpacked assets" line stays
  product output, for a client with no asset folder, which joins and draws no actors; a folder given but lacking a
  wanted pack declines the join with `AssetPackMissing` (task 5).
- **D-HH3NYQT5LVTDT3SP** (task 1, then 5): the protocol digest covers the shared files' schema, so schema skew is a
  `ProtocolDigest` decline (task 1); the content stage between Announce and Join (`ContentWant`, the
  `SharedContent` message, the `AwaitingContent` state, `mork_core_join`, `mork_core_decline_join`),
  `content_patience_ms` and `capacity.joins_in_flight`; `StructuralContent` and `FullContent` retired,
  `ContentMismatch` appended (task 5; `AssetPackMissing` and `ContentUnusable` by task 3), codes kept with gaps;
  connect judges no content; `asset_packs` and `block_kinds` leave the announcement (task 5).
- **D-NQZOY45L24TQMRQ7** (task 5): the server's block holds its shared content's payload, sent from there.
- **D-WBK5FRXWG7ZVCJJW** (tasks 4 and 5): the new words: the content cache, a cache entry, the payload, the content
  stage; a join is declined, while a cache entry that does not verify is refused (malformed input).
- **The milestone's PLAN 5c**: "hashed into the identity in place of their names" becomes "into the full digest"
  (asset packs count as tuning, harvested at task 2); and, asset-source answered own-install (2026-12-09), its title
  "content cache and asset-pack fetch" and "their contents are hashed" are restated: asset packs come with the
  install, and their contents are identified by the archives' digests.
- **The cache's decision record** (harvested, task 4) and `core/src/identity.rs`'s doc: the content cache keeps
  each server's content apart (content-reach: per-server, owner, 2026-12-09); the content identity is a check
  between honest peers, not proof against a hostile one; nothing may treat a digest as proof across origins until
  it is replaced by a cryptographic one.

No amendment: D-4YGMDV6C6WHJW46H and D-6APLHSJFZUOZ2F3A's placing (the build tools keep `placing`, and the payload is
the one artefact a server sends); D-GFA2WEPZTFD5MWA7 (the cache folder is a core fact already, gaining Windows'
place); D-KLDRXVXUNT5YLWRL (held, with part 4's stated rule on what a server can send, and its test).

## The backlog's claims, checked against the code (2026-12-09, abdbdbc3; again at 75503925)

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
- `capi/src/actors.rs`'s module comment, "the content block stands in for slice 5's", was a code comment that
  task 3 replaced (done).

Checked again at e7382431, against what tasks 4 and 5 build on (2026-12-10). Stale in this design, and fixed:
- `Decline::index` was to go because the decline texts index by it; they index by code already
  (`MorkSettings::from_content`), and its user is the server's counts (`server/src/stats.rs`). Part 4 says so.
- `max_joining` stood beside `server.json`'s capacities, which live in `capacity` with no `max_` prefix
  (`capacity.pending_joins`); it is `capacity.joins_in_flight`.
- The seeding call `mork_core_content_cache_folder` read as the cache folder's name beside
  `mork_core_cache_folder`; it is `mork_core_content_seed`.
- PLAN step 4's handoff named `mork_core_settings`; the call is `mork_core_load_settings`.
- "Keeps the payload in its block": the server's options (`ServerOptions`) are `Copy`; the payload goes in
  `server/src/block.rs#Shared` beside them.
- The announcement's `block_kinds` is also the session's `kinds` (`Session::init`), and `asset_packs` is logged by
  `client/src/visit.c` and bounded by two header constants; part 4 names them.
- The release and connect rules of part 3 rest on `Command::Connect` borrowing the held identity, which task 5
  ends; part 4 drops them with it.
