# Design

This covers tasks 4 (largest-view, B-QQYOWTSUQFIPT4P3) and 5 (view-settings, B-DEKQMUPFJOOSGY5I). Tasks 1 to 3
need no design.

## Problem

### Task 4: the largest view distance that fits
D-VJ4AJBXXRDPTBKNA and D-CBCY4M2MH23FPM7A promise that a client whose budget cannot hold the server's view distance
joins at the largest one that fits and tells the player. Four things in the code stand in the way:
- The server's view distance never reaches the client. `core/src/announcement.rs#MorkAnnouncement` carries the actor
  slots but no view distance. The server refuses a client's follows past its own view distance
  (`core/src/content/server.rs#ServerWorldConfig::max_subscriptions`), and `client/src/visit.c#listen_step` fails the
  visit at the first refused chunk. So a client whose content sees farther than the server fails to join; it is not
  shortened.
- The session's size is fixed by the client's own content before any server is known.
  `capi/src/settings.rs#MorkSettings::from_content` computes `session` from
  `core/src/content/client.rs#ClientWorldContent::session`, which reads the content's one view distance, and
  `client/src/visit.c#open_session` hands that spec to the core unchanged. Neither the announcement nor the budget
  takes part.
- Nothing holds a budget over the whole client. `client/src/report.c#report_block_frozen` keeps a running sum of the
  frozen blocks only to print it, and nothing compares that sum with a limit. Only the content block has a cap of its
  own (`content/local/client.ts`'s `content_block_budget_kib`, held in `capi/src/actors.rs#hold_to_budget`).
- The GPU's terrain store is sized once, at start, from the same content spec
  (`client/src/window_main.c#open_world` into `client/src/terrain.c#terrain_init`). The store mirrors the session's
  pages one to one (D-F63WDL4UOI764WSK), so a session of any other size would not match it.

### Task 5: the view settings pane
The owner wants to try view distances, coarse steps and fog on their own machine while playing, without editing
content (2026-12-17 laptop playtest). Today each is a single content value read once: the view distance
(`content/local/view_distance.ts`) through `MorkSettings::visit_view_distance` into `client/src/visit.c#look`; the fog
through `MorkViewSettings::fog_start_m` and `fog_end_m` into `client/src/sky.c#fog_of` and `client/src/camera.c`;
and both into `capi/src/state.rs#MorkConfig::view_distance_m`, `fog_start_m` and `fog_end_m` for the profile.
Nothing records a player's choice, and no screen offers one. Pools are frozen per block (D-PSG42SGCEEZ762OS), so a
choice larger than the session was sized for cannot be taken into the open block. That includes finer coarse steps,
which need more mesh pages (`ClientWorldContent::mesh_pages`).

## Approach

Both tasks rest on one idea, which is owner call 1. **The session is sized for the largest view distance the player
may choose in it, and the player's choice moves freely below that.** The quantities get names, used the same way in
code, docs and content (D-WBK5FRXWG7ZVCJJW):
- **the session's view distance**: what the session block is sized for. It is the largest view distance content
  offers that fits the client's allowance, the GPU and the server's announced view distance, clamped to that view
  distance on each axis.
- **the player's view distance**: what the player chose, kept in their folder.
- **the view distance in use**: the player's view distance clamped to the session's on each axis.
- **the allowance**: the bytes the budget leaves for the session once the blocks already frozen are counted. It is
  not "room", which already names the session's spare chunk capacity (D-KFVSEX4SLQPSYIIH) and the replica's full
  table (`NoRoom`).

Since the block already holds every choice up to the session's view distance, task 5 never needs a new block during a
session. A different size comes only from the next join, which brings a new announcement and a new allowance.

This amends two structural decisions, subject to call 1, which the lead updates on main after the ruling:
- D-KFVSEX4SLQPSYIIH: "the client states a chunk it looks from and how many chunks each way it sees". Through the C
  API the client now states only the chunk; the view distance in use is the core's.
- D-VJ4AJBXXRDPTBKNA's Why: "view distance is the one capacity a player can trade for memory". The session's view
  distance, set by the budget, the offers and the server, now sets the memory; the player's choice below it frees
  none.

### Task 4: largest-view

**Wire.** `MorkAnnouncement` gains the server's view distance in metres, horizontal and vertical. It is filled in
`server/src/session.rs#join` next to `with_actors`, from the server's world content
(`ServerWorldContent::view_distance`), and is 0 in `MorkAnnouncement::of_this_core`, as `actors` is. It is sent in
metres rather than chunks for two reasons. Content states metres. And the core turns metres into chunks with the one
rule both peers share (`core/src/content/reach.rs#chunks_in_reach`, `reach_chunks`), so a client clamped to the
announced metres keeps exactly the chunks and columns the server lets it follow.

`MorkAnnouncement::is_well_formed` also bounds the view distance by the extent's bounds and `MAX_SUBSCRIPTIONS`.
`announcement.rs` is not among `PROTOCOL_SOURCES`, so under D-4Y4EBIKXBMFBDA77 that new judge needs its case, named
by value, in `core/src/protocol.rs`'s `an_announcement_decodes_within_bounds_named_by_value`.

What the wire change costs:
- `ANNOUNCEMENT_BYTES` and `put_announcement` change, so `PROTOCOL_DIGEST` moves and the golden pin is re-pinned.
  Every older build is then declined at the hello, before any `Announce` is sent, which is expected pre-alpha.
- An `Announce` grows by 8 bytes, sent once per join.
- The ALPN stays as it is. It folds only the start of `Announce` (the build id and the protocol digest), and the new
  fields go after `actors`.
- The record crosses the C API, so `MORK_API_DIGEST` moves too. It is derived, so nobody bumps it by hand.

**Content: the offers.** `content/lib/view_distance.ts#viewDistance` grows its statement from one view distance into
the offers: the view distances offered as horizontal and vertical pairs, the default among them, and the coarse
options. They land here, not with the pane, because the plan walks them. A statement of a single view distance stays
valid and offers only it, which is how a measured set keeps its rung. They are shaped into `client.json`'s world.
`ClientContent::validate` checks them at load:
- each list is ordered;
- the default is among the offers;
- every offered view distance, at the finest coarse option, passes the core's own bounds (`MAX_SLOTS`,
  `MAX_MESH_PAGES`), so that an impossible offer is a content error at load (PILLARS.md), never a step the plan skips
  without saying. The plan only lowers an offer, so this check is what keeps every planned session within the core's
  bounds.

`core/src/content/client.rs#ClientWorldContent::validate_against_server`, which `core/src/content/local.rs#validate_folder`
holds over a folder's client and server, goes with its doc line. The plan's clamp to the announcement now does its
job at run time, and kept, it would reject every set whose offers pass its server's view distance, which the pane is
built to show as unusable.

Every set that overrides the client's view distance or its coarse steps states its offers by the same rule:
- a set a measured run uses offers exactly its rung, one view distance at one coarse option, so that its session and
  the memory it measures stay those of the rung: `trial.ts`'s rungs, `frame-eyes-near`, `frame-eyes-coarse`,
  `glow-beam-coarse`, and `coarse-look.ts` with its sets;
- `short-view-distance.content.ts`, the base the window runs and CI's `windows-run` use, offers at least two short
  view distances and every coarse and fog option, so that the window UI test has choices to press while its session
  stays small;
- the play sets (`first-person`, `pitch`, `action`, `walkers`) and `test-short-view-distance` state their offers with
  their default among them, and the load check catches any that does not.

**Core: the session's spec from a view distance.** `ClientWorldContent::session`, `resident_chunks`, `columns` and
`mesh_pages` become functions of a view distance and its coarse steps that are passed in, instead of reading the
content's one statement.

What the client lends the session apart from the view distance becomes `MorkSessionTuning` in `MorkSettings`,
replacing `MorkSettings::session`. That covers spare and predicted slots, the crowd and the most remote actors it
draws, predicted builds and the pages per column at each level. The C client still adjusts the crowd and remote
actors for assets and `--actors` (`client/src/window_main.c#init`, `client/src/launch.c#settings_load`), now on the
tuning. This fixes what the backlog item names: the session's footprint no longer comes from a spec that the client
content built before any server was known.

**Core: the plan.** A new call, `mork_core_session_plan`, made after the content is held (`capi/src/state.rs#Api`),
takes as plain data:
- the tuning;
- the allowance in bytes;
- the client's own bytes per mesh page and per resident chunk (its terrain lists and cull tables,
  `client/src/terrain.c`);
- the GPU's most mesh pages: `client/src/terrain.c#storage_block_limit` over `PAGE_BYTES`. That limit depends on the
  GPU and can be below the store at `MAX_MESH_PAGES`, and today `terrain_init` only fails on it.

It walks content's offered view distances from the largest down. Each is clamped on each axis to the announcement's
view distance and sized with the finest coarse option content offers, so that every option the pane shows fits the
block. The first whose mesh pages are within the GPU's and whose footprint plus the client's own bytes fits the
allowance becomes the session's view distance.

The plan answers with:
- the spec;
- the footprint, and the share of it the actors take, which `client/src/visit.c#report_actors_table` now reads
  instead of sizing a bare spec of its own;
- the session's view distance in metres and chunks;
- what bound it, if anything kept it under the server's: the allowance or the GPU. When the server's view distance is
  the smaller, that is the bound.

Through the C API the plan is the only way to size a session. `mork_core_session_begin` sizes from the plan the core
holds, not from a spec the client hands back, so the two cannot disagree, and `mork_core_session_footprint` leaves
the C API with its last caller. The Rust `CoreApi` keeps its begin from a spec and its look with a view distance, for
tests and tools, as D-KFVSEX4SLQPSYIIH keeps the single want and unwant calls beside the look. About fifty tests size
their own sessions (`server/tests/world.rs`'s `SPEC` and `MESH_SPEC`, the scripted client's `begin_world`, the
scenarios, `capi/src/state.rs`, `told.rs` and `walking.rs`), some with tables no offer gives, to fill a table or force
an eviction, and some look with a view distance of their own (`MorkViewDistance::cube(1)` in
`server/tests/scenarios/walk.rs`). Both Rust paths and the plan end in the same spec check
(`core/src/session.rs`), so the C API's per-field bound cases in `capi/tests/c_api.rs` move to that check's module
test, beside the plan's.

The plan runs at the content stage (`client/src/visit.c#content_stage`), before `mork_core_join`, which keeps
D-VJ4AJBXXRDPTBKNA's rule that the view distance is decided before the join.

**When nothing fits.** If not even the smallest offer fits, the plan keeps its failure in the core, and C sends the
decline with a new call, `mork_core_decline_join_for_view_distance`, beside `mork_core_decline_join_for_actors`, since
`mork_core_decline_join` is the call for content-load failures. The decline is `no_view_distance_fits`. Its detail
(D-WKXBE4UQWRSC7MZS) names what bound it and by how much: the allowance against the smallest offer's footprint, or the
GPU's most pages against its pages, and the server's view distance. The server logs and counts it as it does
`too_many_actors`. Its player-facing line goes into `content/local/declines.ts` and `content/local/en.ts` as a
placeholder, since the wording stays the owner's.

**Client C: the budget.** The budget becomes a content value in `content/local/client.ts`, its size and its relation
to `content_block_budget_kib` owner call 3. `client/src/report.c`'s running sum of frozen blocks becomes the ledger
the budget is held over, at each footprint, the content's included (D-PSG42SGCEEZ762OS). The allowance passed to the
plan is the budget less the process, content and UI blocks already frozen. The UI block already includes the script
heap (`client/src/ui_window.c`).

**Client C: the terrain store per session.** `terrain_init` splits in two:
- a start-time part: the pipeline and the colours;
- a per-session part: the store, the staging, the cull and the changed list. It is made at `open_session` from the
  plan's spec and released when the view shows the session `Absent`. Its check against `storage_block_limit` stays as
  a guard, which the plan's bound keeps from firing.

The store keeps the same number of buffers, so `GPU_BUFFER_POOL` does not change.

**Telling the player.** `MorkView` shows the session's view distance and what bound it. When the bound left the
player's view distance short, the base UI shows a `notice` for a content-set time after the join. Each cause is its
own content id, filled with the metres (`fill` in `content/ui/base.luau`), so that the causes are told apart as task 2
tells its causes apart: memory, the GPU and the server. The join log and the profile name the view distance in use
and the session's, as view-once has them name the view distance.

**Tests.**
- Module first:
  - `core/src/announcement.rs`: well-formedness at the new bound and one past it; `of_this_core` announcing no view
    distance.
  - `core/src/protocol.rs`: the re-pinned message; the bound named by value; the new decline's code.
  - `core/src/content/client.rs`: the spec as a function of a view distance, against today's figures at today's
    view distance, as a regression; the offers' checks.
  - `core/src/session.rs`: the spec's bound cases, moved from `capi/tests/c_api.rs`.
  - `capi/src/state.rs`: the plan's cases. The server's view distance binds on one axis. The allowance binds. The
    GPU's most pages bind. Nothing fits, and the decline's detail names the bound. Every coarse option the pane shows
    fits the planned block.
- Then the shared scenario:
  `server/tests/world.rs#a_client_past_its_limit_is_refused_the_extra_chunks_and_stays_while_the_others_are_unaffected`
  already serves a view distance of 0 m with sessions and refusals. It gains a phase: a scripted client whose content
  offers more plans against that announcement, holds every chunk of its session's view distance, and is refused
  none. The allowance binding stays in `capi/src/state.rs`'s module test, where the scripted client would need no
  server to show it.
  `scenarios::handshake::a_client_that_declines_a_server_may_join_another_and_the_declined_server_counts_the_reason`
  gains the `no_view_distance_fits` decline, its detail read in the server's log line as its worldgen case reads it,
  and counted. The scripted client sets its allowance directly, so no test fakes system memory.
- Then a window UI shot: `tools/harness/src/run/window_ui.rs` gains a shot of the memory notice, taken against a
  client whose budget is short through a fixture set. A player-facing option for the budget would be a test hook the
  player could reach.

**Performance surface.**
- The plan sizes a handful of footprints once per join, never in a frame.
- The session block, and its init stall at the join (B-XPGFJ6GACLA4TNIO, 22 to 53 ms at about 100 MB on the
  reference machine), now grow with the session's view distance rather than the player's. While the base set's server
  view distance is its default (owner call 4), nothing grows beyond task 3's default.
- The terrain store is now made at the join, which adds GPU buffer creation to the join.
- Both are measured on the smallest existing run that shows them: the view trial's join and frame run at the default.
  The `perf:` line records what grows.

### Task 5: view-settings

**Content: the choices.** Task 4's offers gain the fog options, which land here because fog's end moves into the
mechanism with this task. The units of the coarse and fog options are owner call 5. The server's view distance is
stated apart from the client's default only if owner call 4 says so. `view.json` keeps the fog's `to_sky`. Content
keeps every value; the code only chooses among them, and the load check grows to the fog list.

**Fog ends at the edge of the view distance.** The fog's end is the horizontal view distance in use, and content
states only the fog's start, as an option, and `to_sky`. This is a limit of the mechanism (PILLARS.md): the far plane
is the fog's end (`client/src/camera.c`), so an end past the edge of the held chunks would show the cut, and no
content asks for fog that ends short of it. Today the TypeScript shaping keeps the two equal; at run time only the
mechanism can. `FogContent::end_m` goes. `client/src/sky.c#fog_of` and `client/src/camera.c`'s far plane read the view
distance in use from `MorkView` instead of `MorkViewSettings`.

**Core: the player's choice, held and kept.** `MorkConfig`'s `view_distance_m`, `fog_start_m` and `fog_end_m` are
replaced by the offered choices. `mork_core_init` reads the player's view settings file from the player's folder, as
it reads their key (`core/src/net/trust.rs#PLAYER_KEY`, `KNOWN_SERVERS`). A new core module
(`core/src/view_choice.rs`) owns the choice:
- the file's text form: one line per setting, in metres and shares, never indices, so a choice outlives a change to
  content's lists;
- snapping each kept value to the nearest offer at or below it, or to the smallest offer when it is below every one;
- clamping the choice to the session's view distance.

A missing file gives content's default. A damaged or unreadable one also starts at content's default, says so in the
log and in the notice, and is replaced at the next keep. A preference is not a key, so blocking the start for it, as
D-AJ7XTDFRVXWW5TVH does for an unusable key, would cost the player more than it protects.

`MorkView` shows:
- the player's choice;
- the view distance in use, in metres and chunks, with its fog;
- the offers, each with whether it fits the session and, if not, why: the server or the session.

A new call, `mork_core_choose_view`, takes a setting and an offer's index. An offer past the session's view distance
is refused (`NoRoom`). Otherwise the call re-aims the replica with the chunks of the view distance in use
(`core/src/replica.rs#Replica::look_from`). `mork_core_look_from` then takes only the centre, which is the C API's
half of the amendment to D-KFVSEX4SLQPSYIIH. The profile records the view distance in use when it is taken
(`capi/src/profile.rs#ViewDistanceAndFog`), not the start's.

A smaller view distance lets nothing go at once. The replica gives chunks up farthest-first when it needs room, as
today, so stepping back up re-fetches nothing it still holds. A larger one, up to the session's, fetches the new ring
at the replica's usual bounded pace.

**Kept in the player's folder.** C calls a new `mork_core_keep_view_settings` when the pane closes, as the pane's
open state is the client's and the core cannot see it close. It writes the file only when the choice changed since
the last keep, never on each press. The write reuses the draft-and-rename helper as it is
(`core/src/net/trust.rs#Draft`), which moves to a shared place so both writers use one: the draft and the folder are
synced, so a crash leaves the old choice or the new one, never half of either. It is not written under the keys'
lock, as it is a preference, not a key. A failed write is a line in the log and a `notice` naming the file, as the
pane it came from has closed; play goes on.

**Client C: the open panel.** The open state is the client's, as the devtools panel's is (D-VZPQDJVWHHPG62Y5).
`client/src/devtools_keys.c` becomes the client's one record of which panel is open, the devtools or the view settings
pane, with at most one open at a time, and is renamed `client/src/panels.c` (with its test) so that its name says so:
- the view settings key, a control in `content/local/client.ts`, opens and closes the pane while in the world. An
  Escape menu does not exist and is out of this slice's scope; the key is a content default the owner can change;
- Escape closes it, and closing it keeps the choice;
- the walk's keys are held while it is open.

Draw lists built for another panel state stay inert, as they do today.

**Luau.** `content/ui/types.luau` gains:
- a `view_settings` record on the view model, present only while the pane is open: the three lists of offers, each
  with its words, whether it is on, whether it can be used, and why not;
- a `notice`, task 4's line, which the keep's failure reuses;
- one intent, `{verb = "view_settings", setting = …, choice = …}`.

`client/src/ui_tree.c` reads the intent into `UiAsk`. `client/src/window_main.c#act` passes it to
`mork_core_choose_view`. `content/ui/base.luau` draws the pane as a window of three rows of toggles, the chosen one on
and the ones past the session's view distance disabled with a line saying why. These are existing node kinds, so no
node kind, built-in or library is opened (D-XWZZ4ZLC54CTEBWR). The labels' numbers are shaped in C
(L-QWDERIZ4T6W2FRMM) or filled into content's templates. The words are ids in `content/local/en.ts`, and the layout
is the script's, so all of it is moddable.

**Tests.**
- Module first:
  - `core/src/view_choice.rs`: the file round-trips; snapping to a shrunk list and from below every offer; a missing
    file and a damaged one give the default; the clamp to the session's view distance.
  - `core/src/content/client.rs`: the fog list's checks.
  - `capi/src/state.rs`: choosing a smaller view distance re-aims the replica without a new block; choosing past the
    session's view distance is `NoRoom`; a keep with no change writes nothing; the profile names the view distance
    in use.
  - `client/src/panels_test.c`: the panel routing.
  - `client/src/ui_test_main.c` and `client/tests/ui-rejects/`: the new intent and a bad one.
  - `core/src/content/player_text.rs`: the new ids.
- Then the shared scenario: the same `world.rs` phase has its scripted client choose past the session's view
  distance, which the 0 m server leaves as its only choice, and be refused while its follows stay. A smaller choice
  within an open block has no room to show under a 0 m server, so it stays with `capi/src/state.rs`.
- Then window UI: `window_ui.rs#phase_trusted`'s in-world visit opens the pane, takes a nearer view distance and
  another fog, and closes it, with shots named for each press (the `playing-<n>-<key>` form, so that
  L-G43VZPUGZADF4NJD's overwrite cannot hide a state). A second client run on the same player folder logs the kept
  choice at its join and shows it on in the pane's shot. That run is the restart.
- Last, the owner in play on the demo server, with the client manual updated.

**Performance surface.**
- The pane is a modal screen that runs only while open (D-KLDRXVXUNT5YLWRL). Its script's per-frame cost is read
  from the UI script's existing figures in the window run.
- A change of view distance re-aims the replica, whose work per pump is already bounded.
- A larger one streams its new ring within the burst ceiling.
- The keep runs on the main thread once per pane close with a change: a small write and two syncs, the file's and the
  folder's, timed in its log line. That stall is accepted for a write the player makes at most once per close, the
  reasoning D-PIAEOLWOK77F3LCH gives for a profile's write in the frame.
- The gap to measure: after a shrink, chunks held past the view distance in use stay in the block until room is
  needed. They cost the cull, not the draw, as the far plane follows the fog. The frame run at a nearer choice inside
  a larger block, against one sized for it, shows that cost. If the run cannot be had in this task, it goes in the
  `perf:` line as backlog.

## Alternatives considered

- **Size for the player's view distance and rejoin to grow.** The block is sized for the choice. A larger choice ends
  the session, leaves and joins again: no wire change beyond task 4's, and memory follows the choice. It lost because
  each step up costs a full join and re-stream, seconds on a LAN, while the owner is feeling out view distances. On a
  full server the seat can also be taken in between.
- **Size for the choice and take a new block on the same connection.** This keeps the seat and the actor. The server
  still follows the old session's chunks (nothing tells `server/src/sim.rs#follow`'s table that a session ended while
  its connection stays), so it needs either a wire message to let every follow go or a bounded stream of unwants
  before the release. That is more mechanism, and every step up still re-streams the world.
- **Larger choices apply at the next join.** This is the least code, but it fails "changed while playing" for any step
  up.
- **The client clamps to the server without a wire change,** by reading the server's content. Shared content does not
  carry the server's local `server.json`, which is not sent (`scenarios::cache::a_server_sends_only_its_shared_files_never_its_local_ones_or_its_ui`).
  The announcement is where D-VJ4AJBXXRDPTBKNA puts per-client caps.
- **The client walks the offers in C,** asking the core for each footprint. The comparison is a rule over the core's
  footprints, so it belongs in the core (D-WAITJHUJJGGWCIPM). C passes the allowance, the GPU's most pages and its own
  bytes per page and per chunk as plain data.
- **Only the plan, in Rust as in C.** The tests that size tables no offer gives would then each need a content set of
  their own, or a test-only way into the plan, which is a second path in all but name.
- **A GPU budget instead of the GPU's limit.** The limit is the driver's and binds first on the machines it binds at
  all; a budget is owner call 2.
- **Keeping `validate_against_server` over the default only.** It would check a value nothing depends on once the
  clamp holds the server's bound.
- **A slider node for the pane.** Toggles already make a choice among content's offers. A new node kind opens the UI
  surface (D-XWZZ4ZLC54CTEBWR) for no screen that needs it.
- **The pane inside the devtools panel.** That panel exists only where content enables devtools, and a player's
  settings are not a developer tool.
- **Keeping fog's end in content.** It would be a second statement of the view distance that a run-time change makes
  disagree.
- **An unsynced keep.** It saves the two syncs but gives up the old-or-new guarantee on filesystems that reorder an
  unsynced rename, for a write made once per close.
- **Writing the view settings file on the net runtime, as the pins are.** That adds a command and an event pair for a
  write the player triggers at most once per pane close.
- **The client fails locally when nothing fits, without a decline.** The server would log nothing, and
  D-WKXBE4UQWRSC7MZS asks a failed join to leave its cause where an operator looks.

## Risks & open questions

Calls for the owner, the recommended option first. The memory figures scale today's 100 MB at 128 by 48 (15,925
chunks) by chunk count and are estimates until the plan's module test prints them; the join's init stall
(B-XPGFJ6GACLA4TNIO, 22 to 53 ms at 100 MB on the reference machine) grows with them.

1. **Is a larger view distance taken while playing at once, by sizing every session for the largest one allowed?**
   - (a) Yes: memory and the join stall follow the largest allowed (about 190 MB at 128×96, 370 MB at 256×48), not
     the choice. Amends D-KFVSEX4SLQPSYIIH and D-VJ4AJBXXRDPTBKNA's Why.
   - (b) No: size for the choice; a larger choice leaves and rejoins.
   - (c) No: a larger choice applies at the next join.

   Why (a): the playtest asks to feel out view distances in play, and each rejoin costs seconds and maybe the seat.
2. **Should there be a GPU memory budget?**
   - (a) No: the plan is bounded by the GPU's own storage limit, and `MAX_MESH_PAGES` keeps the terrain store with
     staging under about 0.4 GiB, held by a static assertion.
   - (b) Yes, a content value checked by the plan.

   Why (a): the driver's limit already shortens the view distance on a GPU that cannot hold it.
3. **What is the client's memory budget, and does the content block keep its own cap?**
   - (a) 2 GiB as one content value; the content block's 64 MiB cap folds into it.
   - (b) 2 GiB, with the 64 MiB content cap kept beside it.
   - (c) The larger of 2 GiB and 1/16 of system memory, as D-CBCY4M2MH23FPM7A says.

   Why (a): one statement of the budget, and no session within the core's bounds (several hundred MB) reaches 2 GiB.
4. **How far does the base set's server see?**
   - (a) The largest offered view distance, so the pane can go past the default on the demo server: every join takes
     that session (call 5's (a): about 290 MB at 160×96, against 190 MB at the default).
   - (b) The default, as today; the pane only shortens.

   Why (a): trying farther view distances is what the pane is for.
5. **Which view distances does content offer?** `MAX_SLOTS` caps the offers: 192×128 m is 85,833 chunks with the
   kept ring, past 65,536.
   - (a) 64×48, 96×64, 128×96 (the default), 160×96 (46,225 chunks, about 290 MB).
   - (b) The four of (a) and 192×96 (65,025 chunks, about 410 MB), which leaves almost no slots for the spare and
     predicted chunks under the bound.
   - (c) 64×48, 96×64 and 128×96 only.

   Why (a): one step each side of the default, and the largest well inside the bound.
6. **In what unit are the coarse and fog options offered?**
   - (a) Shares of the view distance: coarse from 3/8 and 5/8, from 9/16 and 3/4 (the default), or from 3/4 and 7/8;
     fog from 1/2, 5/8 (the default) or 3/4.
   - (b) Metres.

   Why (a): an option then means the same look at every view distance, as `content/sets/trial.ts` already scales them,
   while metres go unused or past the edge at a short view distance.

Other risks:
- The digest moves with the announcement and the new decline. Every older build declines the newer one, including the
  owner's client against a demo server built from another commit. That is expected, but the demo and the client must
  be built from the same commit.
- The session block's size enters the measured scenarios' memory figures. If call 4 is (a), the base set's baselines
  move, and the first main-line run after it is flagged until it is confirmed.
- The `no_view_distance_fits` decline's words are a placeholder until the owner words it, with the other declines
  (`content/local/declines.ts`).
- Whether a smaller choice should let chunks past it go at once, rather than keeping them as hysteresis, depends on
  the cull's cost measured above. Keeping them follows D-KFVSEX4SLQPSYIIH's room, and changing that is not in this
  slice.
- D-VZPQDJVWHHPG62Y5's refs name `client/src/devtools_keys.c`; the rename leaves them for the lead to update on main.
