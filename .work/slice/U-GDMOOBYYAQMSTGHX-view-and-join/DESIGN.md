# Design

This covers task 3's measured view (default-view, B-B7RWPX6ZUJP6KEZQ), tasks 4 (largest-view, B-QQYOWTSUQFIPT4P3)
and 5 (view-settings, B-DEKQMUPFJOOSGY5I), and a new task 6 (interest-view). Tasks 1 and 2 need no design.

## Problem

### Task 3: the view the reference machine measures at
Task 3 ships the default at 128×96, which joins in 5.7 s on the reference machine against the 5 s join budget
(task 3's Evidence). Every measured run takes its view distance from the content it runs: the frame runs and the
measured scenarios run the base set (`tools/harness/src/run/frame_run.rs`'s `set: "base"`), and the world scenario's
viewer reads the base set's client view distance (`server/tests/support/mod.rs#client_view_distance`, under the
`MORK_CONTENT` that `scripts/world.sh` sets). So the new default would fail every measured run on the join, main's
daily run included. The owner ruled that the reference machine keeps measuring at the settings it used before,
128×48, as its own host's configuration, while the default ships at 128×96 (2026-12-18). Nothing today sets a view
distance per host.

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

### Task 6: zombies told within the view distance
The server tells a client the actors within one box per server, `world.interest`, 96 m each way on the ground and
48 m up and down (`content/local/server.ts`), ranked by `server/src/actors.rs#Interest::rank` for each client in
`server/src/sim.rs#tell`. The view reaches 128 m by 96 m at the default and up to 184 m by 96 m, so a zombie standing
on drawn ground past the box is not shown until it comes within it. The owner ruled that the interest follows each
session's view distance (2026-12-18). The server does not know it: no message of the join carries it (`Join` has no
fields, `core/src/protocol.rs`).

## Approach

Both tasks rest on the owner's ruling (sheet view-and-join, 2026-12-18). **The session is sized for the player's view
distance; a longer pick leaves and joins again, and every other pick is taken at once within the open block.** Memory
follows the choice, which is what D-VJ4AJBXXRDPTBKNA says it should. The quantities get names, used the same way in
code, docs and content (D-WBK5FRXWG7ZVCJJW):
- **the player's view distance**: what the player chose, kept in their folder.
- **the session's view distance**: what the session block is sized for at the join. It is the player's view
  distance, or the largest offer below it that fits the client's allowance and the GPU, clamped on each axis to the
  server's announced view distance. The block is sized at the finest coarse option content offers at that view
  distance, so that a coarse or fog pick never needs a new block.
- **the view distance in use**: the player's view distance clamped to the session's on each axis.
- **the allowance**: the bytes the budget leaves for the session once the blocks already frozen are counted. It is
  not "room", which already names the session's spare chunk capacity (D-KFVSEX4SLQPSYIIH) and the replica's full
  table (`NoRoom`).

A shorter pick re-aims within the open block, and a longer one back up to the session's view distance does too. Only a
pick past the session's view distance needs a larger block, and it gets one from a new join (task 5, "The rejoin").

This amends one structural decision, which the lead updates on main:
- D-KFVSEX4SLQPSYIIH: "the client states a chunk it looks from and how many chunks each way it sees". Through the C
  API the client now states only the chunk; the view distance in use is the core's, as the player's choice is.

D-VJ4AJBXXRDPTBKNA holds as it stands: the session is sized from the player's view distance within the announced
cap. D-CBCY4M2MH23FPM7A gains the share the owner named for its memory budget, 1/8 of system memory (Client C: the
budget), which the lead records with its consequence: the formula holds on every machine, so the reference machine's
32 GiB give it 4 GiB where the record says 2 GiB, as the owner meant (2026-12-18).

The owner's later rulings on the same sheet (2026-12-18, after task 3's runs) set what the budgets judge and what the
server tells:
- **default-join**: the default ships at 128×96, and the reference machine keeps measuring at 128×48, the view it
  used before, as host configuration (Task 3: the measured view).
- **rejoin-wait**: the rejoin stays, and the join budget holds for the first join at the configured view only. A
  first join at a longer kept choice, and a rejoin to a longer pick, are the player's choice and unbudgeted: at
  160×96 about 9 to 10 s and at 184×96 about 11 to 13 s, estimated, not measured.
- **actor-interest**: the actors told to a client follow its session's view distance (Task 6: interest-view).

So D-CBCY4M2MH23FPM7A changes in two lines, which the lead records on main:
- its view distance line: 128 m by 48 m, coarse from 48 and 96 m, is the view the reference machine measures at,
  a tracked statement that deploy and the suite select (Task 3), and not the shipped default (128×96); every budget is
  still measured at it, and the suite's pinned targets too;
- its join line: "join to a playable view within 5 s on a LAN" judges the first join at the configured view only.
D-JVZKFAZKHJMQBQBJ's tiers stay "by distance within a player's interest", and that interest is now the session's
view distance rather than one server-wide box, which the lead notes on it.

### Task 3: the measured view

Task 3 carries it, as its own merge is what would fail the measured runs; it merges with the default's change, not
after it.

**What "the settings" are.** The base set's view is one statement, `content/local/view_distance.ts`, from which its
server's view distance, its client's view distance and coarse steps, and its fog all come (`content/local/server.ts`,
`client.ts`, `view.ts`), and every other set inherits it unless it overrides a part. Before task 3 it said 128×48,
coarse from 48 and 96 m, fog from 80 m; task 3 makes it 128×96, coarse from 72 and 96 m. "The same settings as before"
is that whole statement as it was, so the reference machine measures the old mesh workload too (the coarse steps
decide the mesh pages, `ClientWorldContent::mesh_pages`), and its server sees 128×48, as before. That reading
settles the earlier question of the server: the files hold one statement, not a client part and a server part.

**The mechanism: a measured view statement, compiled.** The old statement is kept, tracked, as
`content/measured/reference-machine.ts`, beside the shipped one, so it is reviewed like any content and the two are
told apart by name. The content compiler (`tools/content`, its evaluator `tools/content/evaluate.mjs`) takes a
statement's name and resolves `content/local`'s import of its own statement to it, compiling every set into a tree
of that name beside the shipped one (`content_root`, `scripts/env.sh`), never into the shipped tree. Every set that
inherits the default takes the measured view, and a set that states its own keeps it: the view trial's rungs
(`content/sets/trial.ts`), `trial-view-128-up-96`, `frame-eyes-near`, `pitch` and the rest. Nothing a run starts
reads a view of its own, so no launcher changes: `frame_run.rs`'s runs, the measured visits of `visit_run.rs`
(`ui-screen`, `shot`), and the world scenario's viewer and scripted clients all read the compiled sets. After task 4
the statement offers exactly 128×48, as a measured set offers exactly its rung, and after task 5 the pane shows it
alone. This replaces the launch flag and the support's own reading of the view that 656a6553 proposed, which every
launcher and scripted client had to carry and each could miss.

**Who selects it.** Two callers, each explicitly and in tracked code, and no host-wide setting, since one would
reach every bundle the host makes:
- `scripts/deploy.sh`, whose bundles are the reference machine's runs: it asks `scripts/bundle.sh` for the
  `reference-machine` tree, and AGENTS.md's reference machine line says so, in task 3's branch. Every other bundle,
  `scripts/bundle-archive.sh`'s (playtests, `trial-actors` and `trial-players` archives on other machines, and
  `mise run sizes`'s), keeps the shipped tree, so the owner never receives the measured view and `sizes.jsonl`'s
  `kind` and `commit` key names one tree only (`tools/harness/src/sizes.rs`).
- `scripts/test.sh`, the suite's parent, which selects the tree before its steps, so that `scripts/fixtures.sh`'s
  compile, nextest and every lookup read it (below).

**It fails closed.** The bundle's stamp records the tree its content came from, shipped or named, so each run's
provenance names the view it measured. A reference deployment is marked by `MORK_DEPLOY_TARGET`, which
`scripts/deploy.sh` sets for every run it ships there (a trial report records it as its machine's provenance,
`tools/harness/src/trial/report.rs`). `scripts/bundle-run.sh` refuses, before it starts, a run that measures
(`budget_run_measures`) under `MORK_DEPLOY_TARGET` from a bundle of the shipped tree, naming the selection. A run
that measures nothing judges no budget and is not refused. An archive run on another machine carries no
`MORK_DEPLOY_TARGET` and is not refused either: `scripts/scenarios.sh` still judges it against the budgets whenever
it measures, but its results are that machine's, not the reference machine's evidence, so its view decides no
budget. A name
with no statement fails the compile on the build host.

**CI's suite.** `scripts/test.sh` runs `scripts/fixtures.sh` as a child, so the suite's tests read no variable that
script exports: `server/tests/support/mod.rs#content_folder` falls back to the `test` set, through
`test-support/src/content.rs#compiled`, which reads `$MORK_OUT/content/<set>`. The `test` set inherits the base
set's statement, so at the shipped 128×96 `world::viewer` would open 1.92 times its chunks against its pinned 19.8 s
(`.config/test-targets.txt`, 1.5 times its 13.2 s at 128×48). `scripts/test.sh` exports the selection itself, and
every reader of the compiled content takes the selected tree from it: `scripts/env.sh`'s `content_root`,
`test-support/src/content.rs#compiled` for the Rust tests, and the harness's
`tools/harness/src/layout.rs#content_root`, through which the suite's headless C tests and the runs read their
sets. So the suite keeps the `test` set and its workload, and no target moves. `tools/harness/tests/checkout.rs`'s
layout agreement test, which holds the harness's content root to `env.sh`'s, covers both trees, the shipped and a
selected one. The effective view is tested: the world scenario's viewer reports its session view distance
and coarse steps, and the suite's viewer asserts the measured statement's. Task 3's Evidence carries CI's
`world::viewer` time against the 19.8 s. The shipped default stays covered: `scripts/content.sh` compiles and
validates its tree in every suite run, and the offers and the pane (tasks 4 and 5) are tested in their modules on
stated values.

**The shipped default's evidence.** The view trial does not measure it: every rung is 48 m up and down with coarse
steps at 3/8 and 3/4 (`content/sets/trial.ts#view`), so `trial-view-128` is 128×48 with steps at 48 and 96 m. Its
figures come from `trial-view-128-up-96`, a set that states 128×96 with coarse from 72 and 96 m on the trial's
viewpoint, run as `mise run deploy <unit> frame-unsynced trial-view-128-up-96` (task 3's Evidence). It states its
own view, so the measured tree leaves it as it is and it repeats under any deploy.

**Which joins the budget judges.** The owner ruled that the join budget holds for the first join at the configured
view. Of the join figures `tools/harness/trials.json` judges in the world scenario, `viewer.join_to_playable` is the
configured viewer's first join; `join.strangers.stepping.slowest` and `join.known.stepping.slowest` are the crowd's
two joins, which are neither at the configured view nor, the second, a first join. The owner chose the viewer's
join alone (join-gate, 2026-12-18): the crowd's two stay printed and compared with earlier runs but fail nothing. The view
trial's `join` at each rung is the trial's finding, which rungs join within 5 s, and not a standing budget: a trial
reports its rungs and fails no main-line run.

**Tests.** `tools/harness`: a bundle stamped with the shipped tree is refused for a measuring run under
`MORK_DEPLOY_TARGET`, and not for a run that measures nothing nor for one without the marker, as an archive's on
another machine; the stamp names the tree. `scripts/bundle-archive.sh` makes a bundle of the shipped tree while
`scripts/deploy.sh`'s is of the measured one. `tools/content/tests`: under the measured statement the base and test
sets' server and client have 128×48, coarse from 48 and 96 m, fog from 80 m, `trial-view-*` sets keep their own,
and a name with no statement fails the compile. `test-support`: `compiled` reads the selected tree.
`tools/harness/tests/checkout.rs`: the harness's content root agrees with `env.sh`'s for the shipped tree and for a
selected one.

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
options. They land here, not with the pane, because the plan walks them. The base offers 64×48, 96×64, 128×96 (the
default), 160×96 and 184×96 (owner, 2026-12-18). The base set's server sees the largest offer (owner, same sheet), so
`viewDistance` shapes the server's view distance from the largest offer rather than from the default, and the two
stay one statement.

The coarse options, and the fog's start, are shares of the view distance in use, as `content/sets/trial.ts#view`
already scales them (coarse from 3/8 and 3/4, fog from 5/8), so that an option means the same look at every view
distance, where an option in metres would go unused or past the edge at a short one. The values stay content's and
are judged in play through the pane. The base offers coarse from 3/8 and 5/8, from 9/16 and 3/4 (task 3's 72 and
96 m at 128 m, the default), or from 3/4 and 7/8, and fog from 5/8 (today's 80 m at 128 m), which task 5 grows into
a list of options.
Sizing every block for the finest option, so that a coarse pick never rejoins, costs at 128×96 16,544 mesh pages more
than the default option would: about 13 MB of session block and 40 MB of GPU store, whatever coarse option the player
picks. A statement of a single view distance stays
valid and offers only it, which is how a measured set keeps its rung. They are shaped into `client.json`'s world.
`ClientContent::validate` checks them at load:
- each list is ordered: the view distances strictly increasing across the ground and not decreasing up and down (the
  base's 128×96, 160×96 and 184×96 share 96 m), and the coarse options level by level, so that the finest starts
  each coarse level no nearer than any other option;
- `mesh_pages_per_column` does not grow from one level to the next coarser one, so that, with the ordering above,
  the finest coarse option needs the most pages at every view distance, and sizing for it fits every option. A
  coarser level meshes the same column from fewer, merged voxels (`core/src/session.rs`'s level, 0 for every voxel),
  so a figure that grows is a mistake in the measured figures, caught at load. The check is preferred to sizing at
  the most pages over every option: the block stays sized at one named option, which the figures here and the
  profile cite, and the load check states the fact the sizing rests on instead of the plan working round content
  that breaks it. The base's `[72, 21, 13]` passes;
- every offered horizontal view distance is at least the minimum rendered view distance (Core: the plan);
- the default is among the offers;
- every offered view distance, at the finest coarse option, passes the core's own bounds, as the one view distance
  does today (`core/src/content/client.rs`: at most `MAX_SLOTS` less `CONE_SLOT_RESERVE` less one resident chunks,
  64,849, with the spare and predicted slots inside the same bound, and `MAX_MESH_PAGES`), so that an impossible
  offer is a content error at load (PILLARS.md), never a step the plan skips without saying. The plan only lowers an
  offer, so this check is what keeps every planned session within the core's bounds. 192×96 (65,025 chunks) fails it;
  184×96 (60,025) is the largest that passes at 96 m up and down.

`core/src/content/client.rs#ClientWorldContent::validate_against_server`, which `core/src/content/local.rs#validate_folder`
holds over a folder's client and server, goes with its doc line. The plan's clamp to the announcement now does its
job at run time, and kept, it would reject every set whose offers pass its server's view distance, which the pane is
built to show as unusable.

Every set that overrides the client's view distance or its coarse steps states its offers by the same rule:
- a set a measured run uses offers exactly its rung, one view distance at one coarse option, so that its session and
  the memory it measures stay those of the rung: `trial.ts`'s rungs, `frame-eyes-near`, `frame-eyes-coarse`,
  `glow-beam-coarse`, and `coarse-look.ts` with its sets;
- `trial-view-shipped` keeps the shipped offers and coarse options whole, since what it measures is the session the
  shipped offers size;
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
- the player's view distance, which the core holds (content's default until task 5 keeps a choice);
- the allowance in bytes;
- the client's own bytes per mesh page and per resident chunk (its terrain lists and cull tables,
  `client/src/terrain.c`);
- the GPU's most mesh pages in one buffer: `client/src/terrain.c#storage_block_limit` over `PAGE_BYTES`. That limit
  depends on the GPU and can be below the store at `MAX_MESH_PAGES`, and today `terrain_init` only fails on it. It is
  a limit on one buffer's size, not the GPU's free memory (GPU memory, below);
- the least horizontal view distance the caller draws: the window passes the minimum rendered view distance, and a
  headless client, which draws nothing, passes 0.

It walks content's offered view distances from the player's down. Each is clamped on each axis to the announcement's
view distance and sized with the finest coarse option content offers, so that every coarse option the pane shows fits
the block. The first that is not clamped below the least the caller draws, whose mesh pages are within the GPU's and
whose footprint plus the client's own bytes fits the allowance becomes the session's view distance.

**Fog ends at the edge of the view distance.** The fog's end is the horizontal view distance in use, and content
states only the fog's start, as a share of it, and `to_sky`. A session shortened at the join needs this at once, so it
lands with the plan and not with the pane: fog fixed at the default's 128 m would show the cut edge of a 64 m session.
It is a limit of the mechanism (PILLARS.md): the far plane is the fog's end (`client/src/camera.c`), so an end past
the edge of the held chunks would show the cut, and no content asks for fog that ends short of it. Before this task
the TypeScript shaping keeps the two equal; at run time only the mechanism can, and the minimum rendered view distance
(next) keeps the view distance in use, and so the fog's end and the far plane, past the near plane.
`FogContent::start_m` and `end_m` go, and with them the load check that the fog starts before it ends
(`core/src/content/view.rs`'s `start_m < end_m`). Its place is taken by a load check on the share: at least 0 and below
1, so that the fog's start lies below its end at every view distance in use, as the fog divides by their span
(`client/src/sky.h`). `client/src/sky.c#fog_of` and `client/src/camera.c`'s far plane read the view distance in use
from `MorkView` instead of `MorkViewSettings`: the player's before a session opens, then the plan's, kept through a
rejoin's gap as the terrain store is.

**The minimum rendered view distance.** A valid announcement may say 0 m, as the shared scenario's server does, and a
clamp to it would give the window a fog ending at 0 m and a far plane at it, behind the near plane: no projection and
no fog. So the window draws no session shorter than one chunk edge across the ground (`CHUNK_EDGE_METRES`, 8 m).
Why that edge: a view distance reaches whole chunks, rounded up (`core/src/content/reach.rs#reach_chunks`), so any
from 1 to 8 m holds the same box, one chunk each way, and one under 8 m only closes the fog inside chunks the session
holds anyway, saving nothing. 0 m reaches no chunk past the player's own (the session still holds 9 chunks, with the
kept ring), and has no fog end to draw at all. The limit is one public constant, `MIN_RENDERED_VIEW_METRES`, beside
the near plane's bounds in `core/src/content/view.rs`, which content's load check reads. C reads it as
`MORK_MIN_RENDERED_VIEW_METRES` from the generated header, stated in `capi/src/state.rs` and held equal to the core's
by a compile-time assertion, as `MORK_PAGE_QUADS` is, so C never restates the 8. One chunk edge lies past the largest
near plane content may set (`MAX_NEAR_METRES`, 0.125 m), and the fog's start is a share below one of the view
distance in use (checked at load), so the far plane always lies past the near plane and the fog's start
below its end, at every announcement. A server whose view distance clamps every offer below it is a server the window cannot play on: the
plan finds nothing that fits, and the decline names the server as its bound (When nothing fits). A headless client
holds the 0 m session as today, since it draws no frame.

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

**Client C: the budget.** The budget is the larger of a floor and a share of system memory, as D-CBCY4M2MH23FPM7A
states it, with the share the owner named: 2 GiB and 1/8 (owner, 2026-12-18), both content values in
`content/local/client.ts`. The system's memory is read once at start through a new call in `client/src/platform.c`,
one per OS (Linux, Windows), the only part of this that is not the same on every platform; a read that fails leaves
the floor and says so in the log. `client/src/report.c`'s running sum of frozen blocks becomes the ledger the budget
is held over, at each footprint, the content's included (D-PSG42SGCEEZ762OS). The allowance passed to the plan is the budget less the process, content
and UI blocks already frozen. The UI block already includes the script heap (`client/src/ui_window.c`). The budget is
held over the blocks the client lends the core, while D-CBCY4M2MH23FPM7A's figure is resident memory; the blocks are
the part that grows with the view distance, and the rest stays a measured figure.

The content block's own cap (`content_block_budget_kib`) folds into this budget: `capi/src/actors.rs#hold_to_budget`
holds the content footprint to the allowance the ledger leaves it, and the content value goes. Two caps over one
ledger would be two statements of one limit, and content is already bounded by `MAX_SHARED_CONTENT_BYTES` and the
asset packs installed.

The core's bounds cap a session near 0.8 GB (65,536 slots and 2^18 mesh pages), so under a floor of 2 GiB no shipped
offer reaches the budget, and the memory notice fires only through the test fixture. The budget's line in the plan
guards a lower floor or a larger bound, not today's play.

**Client C: the terrain store per session.** `terrain_init` splits in two:
- a start-time part: the pipeline and the colours;
- a per-session part: the store, the staging, the cull and the changed list, made from the plan's spec. Its check
  against `storage_block_limit` stays as a guard, which the plan's bound keeps from firing.

`client/src/visit.c` is shared with the headless client, which has no terrain, so the window owns the per-session
part, as it owns the content's recolouring through `VisitHold`: the visit gains a second callback beside it, called
with the plan's spec when it opens a session (`open_session`, before the core's begin). A headless visit passes none.

The store outlives its session, as it does today: the cull goes on once the session and its pages are gone
(`client/src/terrain.c#terrain_upload`), and a run whose camera flies on after its visit ends
(`client/src/window_main.c#stays_for_path`) still sees the world it was shown. So the window holds at most one store,
from the first session's open to the client's end:
- the callback destroys the store it holds, if any, and makes the new session's in its place, so two stores never
  coexist, in memory or in the GPU buffer pool, which holds one store's buffers (`TERRAIN_GPU_BUFFERS`), and
  `GPU_BUFFER_POOL` does not change;
- `visit_release` does not touch it, and the window destroys it at its end, where `terrain_shutdown` runs today;
- before the first session opens (the connecting, trust and content frames), there is no store, and the frame neither
  culls nor draws terrain. Today it culls and draws an empty store there, so nothing on screen changes;
- through a rejoin's gap, the old store stays drawn, as after a leave today, under the joining screen, until the new
  session's open replaces it.

**GPU memory.** D-CBCY4M2MH23FPM7A's 1 GiB of GPU memory stands, and nothing here changes it. The plan checks the
driver's limit on one storage buffer's size, which a store past it fails at once on a given GPU. That limit says
nothing of the memory the GPU has free: the store is eight buffers (`TERRAIN_GPU_BUFFERS`) and twelve allocations
(below), beside the actors', the beams' and the world target's, and their sum can fail to allocate below the
per-buffer limit. What holds that sum is
the budget: the static assertion below keeps the largest store within it, and a GPU short of 1 GiB free is outside
what the game is built for. The risk left is a GPU that lacks the memory anyway:
- a buffer the driver refuses at the make fails the session as a session block that cannot be had does
  (`client/src/visit.c#open_session`), the visit failed with a line naming the GPU and Retry open, as
  `terrain_init` checks each buffer's state today. Under GL, sokol reports every buffer valid whatever the driver did
  (its error checks run in debug builds only, and nothing else reads the GL error state, so earlier calls' errors
  stay pending). So `client/src/terrain.c`, which already calls GL for the limit, clears every pending GL error
  before the store's make and reads until none is left after it, and any out-of-memory among them fails the make the
  same way, as `client/src/light_check.c` clears and reads around its read of pixels;
- a driver that defers the allocation until the buffer is first used reports nothing at the make, and the failure
  comes at a draw as a lost or broken frame the client does not see. The store made at start carries the same risk
  today; a larger offer only raises the store toward the budget's bound, which the assertion already holds.

The terrain store is 816 bytes a page in its storage buffers (the quads, the page header and the two lists of drawn
runs). Its staging buffers are written each frame, so sokol gives each of them a slot per frame in flight
(`SG_NUM_INFLIGHT_FRAMES`, 2): 1,632 bytes a page more, 2,448 in all, and twelve GL allocations for eight buffers. At
`MAX_MESH_PAGES` that is 612 MiB; a static assertion beside `client/src/terrain.c`'s sizes, counting the staging
slots through sokol's constant, holds that under the GPU budget, citing it. Per session it is about 150 MB at
128×96, 225 MB at 160×96 and 306 MB at 184×96 (124,984 pages). On a GPU that shares system memory, as the owner's laptop does, the store is also system memory that the allowance does not
count. The join log states the store's size beside the session's, so that share shows; counting it would need the
client to know its GPU shares memory, which no platform call tells it today.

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
    view distance, as a regression; the offers' checks, 192×96 refused and 184×96 held, an offer under the minimum
    rendered view distance refused, coarse options out of order and pages per column that grow refused.
  - `client/src/platform.c`'s memory read, in the client's C tests: a figure above zero, and the budget as the larger
    of the floor and the share.
  - `core/src/session.rs`: the spec's bound cases, moved from `capi/tests/c_api.rs`.
  - `capi/src/state.rs`: the plan's cases. The server's view distance binds on one axis. The allowance binds. The
    GPU's most pages bind. Nothing fits, and the decline's detail names the bound. Every coarse option the pane shows
    fits the planned block. The zero case: a 0 m announcement with the window's least drawn view distance fits
    nothing, the server named as the bound, and with a headless caller's 0 it plans the one-chunk session.
- Then the shared scenario:
  `server/tests/world.rs#a_client_past_its_limit_is_refused_the_extra_chunks_and_stays_while_the_others_are_unaffected`
  already serves a view distance of 0 m with sessions and refusals. It gains a phase: a scripted client whose content
  offers more plans against that announcement, holds every chunk of its session's view distance, and is refused
  none. The allowance binding stays in `capi/src/state.rs`'s module test, where the scripted client would need no
  server to show it.
  `scenarios::handshake::a_client_that_declines_a_server_may_join_another_and_the_declined_server_counts_the_reason`
  gains the `no_view_distance_fits` decline, its detail read in the server's log line as its worldgen case reads it,
  and counted. The scripted client sets its allowance directly, so no test fakes system memory.
- The server tests' `server/tests/support/mod.rs#client_view_distance`, which `world.rs#viewer` and the world
  scenario's `full8` use, takes the content's default offer, as a player who picked nothing is sized under the ruling.
  The suite and the measured scenarios read the measured tree (Task 3), whose statement offers exactly 128×48 with
  one coarse option and whose server sees 128×48, so their workloads and baselines stay where they were pinned: a
  figure that grows there is a regression, not this design's growth. The growth below is the shipped
  configuration's alone.
- Then a window UI shot: `tools/harness/src/run/window_ui.rs` gains a shot of the memory notice, taken against a
  client whose budget is short through a fixture set. A player-facing option for the budget would be a test hook the
  player could reach.

**Performance surface.**
- The plan sizes a handful of footprints once per join, never in a frame.
- The session block, and its init stall at the join (B-XPGFJ6GACLA4TNIO, 22 to 53 ms at about 100 MB on the
  reference machine), follow the player's view distance, at the finest coarse option rather than the chosen one. A
  client at the default pays the default's block, not the largest offer's, though the server sees farther. The
  blocks below are `core/src/session.rs`'s footprint of each offer on 2026-12-22 (9.2 KB a chunk slot, 3.3 KB a
  column); the stall is the recorded one taken as linear in bytes, so an estimate until `trial-view-shipped` measures
  the default's:

  | view distance | session block | join stall |
  |---|---|---|
  | 64×48 | 75 MB | ≈ 16 to 40 ms |
  | 96×64 | 163 MB | ≈ 36 to 86 ms |
  | 128×96 (the default) | 354 MB | ≈ 78 to 187 ms |
  | 160×96 | 527 MB | ≈ 116 to 279 ms |
  | 184×96 | 684 MB | ≈ 150 to 362 ms |

  128×96 holds the frame budgets on the view trial's viewpoint but joins in 5.7 s, and ships as the default while the
  reference machine measures at 128×48 (owner, 2026-12-18; Task 3: the measured view).
- The terrain store is now made at the join, which adds GPU buffer creation to the join.
- The server's per-seat cost at 184×96, the base and demo servers' view distance under the ruling: each seat's follow
  table holds 60,025 chunks (`server/src/sim.rs#Client::bytes`: a 32-byte subscription each and a position table of
  131,072 slots), about 4.5 MB a seat and 36 MB over 8 seats, against about 2 MB a seat at 128×96. It is in the
  server's block, sized at start. While a seat follows, the ticks and sends grow only with what its client follows.
  Releasing a seat does not: `Sim::release` calls `Client::vacate` in the tick, which clears both position tables
  whole (`PosTable::clear`, `entries.fill(None)`), so a leave or a rejoin's release costs the tick in proportion to
  the tables, about 2.6 MB of writes a seat at 184×96 (131,072 entries of 20 bytes, `core/src/world/table.rs#Entry`),
  once per leave. The measured scenarios run their server at the measured view (Task 3), so neither the block nor
  the release is on the reference machine's figures; the `perf:` line names them as a gap, for a backlog item to
  measure on a 184×96 server.
- The shipped configuration's block and store are read on a set with the shipped offers, not on task 3's
  `trial-view-128-up-96`, which states one view with one coarse option: a shipped session is sized at the finest
  coarse option offered, not the chosen one, about 16,544 pages more, so that set understates the shipped memory and
  the init work. Task 4 adds `trial-view-shipped`, the trial's viewpoint with the shipped statement's offers and
  coarse options whole, the default picked. It imports `content/local/view_distance.ts` itself, and the measured
  tree resolves only `content/local`'s own import of it (Task 3), so the set keeps the shipped offers under any
  deploy. It runs as `mise run deploy <unit> frame-unsynced trial-view-shipped`, its session block, store and join
  in task 4's Evidence beside task 3's `trial-view-128-up-96` figures. No run covers 160×96 or 184×96: a player who
  picks farther plays outside what is measured, which the `perf:` line records as a gap, with rungs like that set's
  as the backlog item that would close it.

### Task 5: view-settings

**Content: the choices.** Task 4's one share for the fog's start becomes a list of options: 1/2, 5/8 (the default) and
3/4. `view.json` keeps the fog's `to_sky`. Content keeps every value; the code only chooses among them, and task 4's
load check on the share holds for each.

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
- the offers, each with what a join would make of it and whether it takes a rejoin;
- whether a rejoin is owed.

Both rest on one rule, the plan's, used alike at the join and in the pane, so that the two never disagree. The core
runs the plan on an offer without sizing a block: clamped on each axis to the announcement, within the GPU's most
pages and within the allowance a rejoin would have, which leaves out the open session's block as the rejoin frees it
first. What comes out is the view distance a join would hold for that offer.
- An offer **can be had** when the plan does not lower it. One it lowers is shown disabled, with why: the server, the
  memory or the GPU, as the join's notice names them. A kept choice past the server, from another server's play, is
  shown on and disabled the same way; it stays the player's choice, and the view distance in use is the clamp.
- An offer **takes a rejoin** when what the plan makes of it is larger, on either axis, than the open session's view
  distance. A rejoin is **owed** when that is so of the player's choice. A session the server, the memory or the GPU
  shortened at the join is what the plan gives for the same choice now, so nothing is owed and closing the pane
  never rejoins into the same session.

A new call, `mork_core_choose_view`, takes a setting and an offer's index. An offer that cannot be had is refused
(`BadArgument`, as the view already showed it unusable; `NoRoom` stays the replica's full table). Any other becomes
the player's choice, and the call re-aims the replica with the chunks of the view distance in use
(`core/src/replica.rs#Replica::look_from`), which stays clamped to the session's until the rejoin.
`mork_core_look_from` then takes only the centre, which is the C API's half of the amendment to D-KFVSEX4SLQPSYIIH.
The profile records the view distance in use when it is taken (`capi/src/profile.rs#ViewDistanceAndFog`), not the
start's.

A smaller view distance lets nothing go at once. The replica gives chunks up farthest-first when it needs room, as
today, so stepping back up re-fetches nothing it still holds. A larger one, up to the session's, fetches the new ring
at the replica's usual bounded pace.

**The rejoin.** A choice that owes a rejoin is had by leaving and joining the same server again, at the pane's close,
after the keep, so that a player stepping through several offers rejoins once. Most of what it needs is there:
- The core connects again once a session is `Closed` and `Absent` (`capi/src/state.rs#connect`, `between_sessions`),
  and a scripted client already leaves and rejoins a server on one core
  (`server/tests/scenarios/walk.rs#rejoin_inside_the_wall_and_stand_on_its_column`).
- The server keeps the character by the player's key (`server/src/characters.rs`): its position, facing and kit,
  kept at the leave (`server/src/sim.rs#take_asks`). A join that arrives before the seat is free waits in
  `sim.rs#admit` until the old session's answers drain, so the new client is never `Replaced`.
- The content stage finds the server's content still held (`held_content_matches`, origin the server) and the
  server's key pinned, so there is no fetch and no question. The plan runs again on the player's new view distance,
  with the allowance as before, since the old session block is freed first.
- The walk already drops a build or a mode asked across a gap and takes the server's facing at the next join
  (`client/src/walk.c#walk_step`), and the terrain store is per session after task 4, replaced through the visit's
  session callback when the next session opens.

What is new is in the client:
- `client/src/visit.c` gains `visit_rejoin`: from `VISIT_LISTEN` it ends the session and disconnects, as the visit's
  own leave does, and at `Closed` and `Absent` releases the block and begins again at `VISIT_CONNECT` instead of
  finishing. It keeps the visit's current centre rather than the content's, for the session's first look. `begin` clears `joined`, so a rejoin that fails
  (a full server took the seat in between, a decline) leaves the visit failed with its cause shown and Retry open, as
  a first join's does. The join's report marks stay the first join's, so measured runs read one join; a rejoin logs
  its own times under its own names.
- The movement mode is kept across the gap. `client/src/window_main.c` reads the granted mode (`view->player.mode`)
  before it calls `visit_rejoin`, and asks for it again once the rejoined player is placed (`player.tick` not 0 after
  `Connected`): asked earlier, the walk drops it while the player is unplaced, and the server places a character
  walking and at rest (`server/src/characters.rs#Character::state`). A flying player so falls for a round trip at
  the placement until the mode is granted again.
- The camera stays where the player's eyes were at the leave, from `visit_rejoin` until the rejoined player is
  placed. Each frame of a session looks from the camera (`visit_look_from`), and an unplaced player's camera goes to
  the path's first viewpoint today (`client/src/window_main.c#place_camera`), so without the hold the rejoined
  session's first wants would be around that viewpoint, not where the player stood. With it they are around where
  the player stood, and the first join is unchanged. A player who left inside blocks while noclipping is placed on
  its column instead (`server/src/sim.rs#admit`), the existing rejoin rule.
- `client/src/window_main.c` calls `visit_rejoin` when the pane closes and the view says a rejoin is owed.
- The figures that live per session are written at the rejoin, as at quit: the walk report (`report_walk`) and a
  profile under a new cause, `MorkProfileCause_Rejoin`, since `connect` and `Connected` reset the walk report and the
  prediction counts. A player trying view distances then has one profile per session, not per setting tried, and the quit's
  covers the last.
- The crowd a set stands (`client/src/actors_scene.c#start`, once per process today) is stood again per session, so
  a set with a client crowd keeps it after a rejoin.
- What the player sees follows the visit's stages (`client/src/ui_window.c#stage_of`). The visit carries a
  `rejoining` flag from `visit_rejoin` until it is `Connected` again; `VISIT_LEAVE` shows as connecting while it is
  set (it shows playing today). The mapping of `VISIT_LISTEN` and `VISIT_LEAVE` moves out of the window's static
  `stage_of` into `client/src/ui_view_model.c`, beside `ui_stage_of_ended_visit`, so the stage tests reach it. The joining screen shows a content line for a rejoin to change the
  view distance, beside task 2's. Its words are a placeholder until the owner words them, as the declines' are. From
  `Connected` the world streams in, as at a first join.

So the world goes when the session ends, the joining screen shows through the leave and the join, and the world
streams back in at the new view distance where the character stood. The join budget does not judge it: it holds for
the first join at the configured view only (owner, 2026-12-18, rejoin-wait). The wait is the leave, the seat's drain
and a join at the longer view, about 9 to 10 s at 160×96 and 11 to 13 s at 184×96, estimated. Other players see the
character leave and return.

The estimate: about 250 to 350 lines of C, core and content beyond the pane without a rejoin, with their tests; no
wire, server or protocol change. That fits within task 5.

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
- Escape closes it, and closing it keeps the choice and rejoins when one is owed;
- the walk's keys are held while it is open.

Draw lists built for another panel state stay inert, as they do today.

**Luau.** `content/ui/types.luau` gains:
- a `view_settings` record on the view model, present only while the pane is open: the three lists of offers, each
  with its words, whether it is on, whether it can be used and why not, and whether it takes a rejoin;
- a `notice`, task 4's line, which the keep's failure reuses;
- one intent, `{verb = "view_settings", setting = …, choice = …}`.

`client/src/ui_tree.c` reads the intent into `UiAsk`. `client/src/window_main.c#act` passes it to
`mork_core_choose_view`. `content/ui/base.luau` draws the pane as a window of three rows of toggles, the chosen one
on, the ones that cannot be had disabled with a line saying why, and the ones that take a rejoin marked so, with a
line saying the closing pane will rejoin. These are existing node kinds, so no node kind, built-in or library is
opened (D-XWZZ4ZLC54CTEBWR). The labels' numbers are shaped in C
(L-QWDERIZ4T6W2FRMM) or filled into content's templates. The words are ids in `content/local/en.ts`, and the layout
is the script's, so all of it is moddable.

**Tests.**
- Module first:
  - `core/src/view_choice.rs`: the file round-trips; snapping to a shrunk list and from below every offer; a missing
    file and a damaged one give the default; the clamp to the session's view distance.
  - `core/src/content/client.rs`: the fog list's checks, a share of 1 refused.
  - `capi/src/state.rs`: choosing a smaller view distance re-aims the replica without a new block; choosing past the
    session's view distance is taken, stays clamped and owes a rejoin; an offer the server, the allowance or the GPU
    would lower cannot be had and is `BadArgument`; a session the allowance shortened at the join owes no rejoin
    for the same choice, nor does a kept choice past the server; a keep with no change writes nothing; the profile
    names the view distance in use.
  - `client/src/panels_test.c`: the panel routing.
  - `client/src/ui_test_main.c`'s stage cases, on the mapping moved into `client/src/ui_view_model.c`: a rejoin's
    leave shows as connecting, a plain leave as playing.
  - `client/src/ui_test_main.c` and `client/tests/ui-rejects/`: the new intent and a bad one.
  - `core/src/content/player_text.rs`: the new ids.
- Then the shared scenario: the same `world.rs` phase has its scripted client choose past the server's view
  distance, which the 0 m server leaves as its only choice, and be refused while its follows stay. A smaller choice
  within an open block has no room to show under a 0 m server, so it stays with `capi/src/state.rs`; the core's
  rejoin is `walk.rs`'s already.
- Then window UI, in two runs on one player folder against one server: `window_ui.rs#phase_trusted`'s server, kept
  running across both and started for three sessions, so the second run is asked no trust question, and no new server
  at its address meets the changed-key refusal that `phase_changed_and_forget` rests on:
  - `window_ui.rs#phase_trusted`'s in-world visit opens the pane, takes a nearer view distance and another fog, and
    closes it. Its session was sized for the default, so the nearer choice is taken in the open block and no rejoin
    happens; the run's checks stay as they are, but for the server's, which move to after the second run.
  - A second client run on the trusting player's folder (`--player`, as `phase_changed_and_forget` passes it) is the
    restart: it logs the kept nearer choice at its join and
    shows it on in the pane's shot, and its session is sized for it. It then flies (the devtools key), opens the pane,
    takes the default, which is past that session, and closes it, so that it rejoins. Its log shows two "holding a
    session" lines, the second with the larger block, two "memory session" reports, the walk report and profile
    written at the rejoin, and the rejoin's own marks; "movement: mode fly" again after the second join, from the
    mode asked once placed; and the player's position, in two new lines, "rejoin: left at <position>" at the leave
    and "rejoin: placed at <position>" at the rejoined placement, the same within a voxel. The server then ends with
    three sessions started and three clean (`Sessions`), and `check_report` and the
    mode list are checked over both sessions. Shots are named for each press and for the rejoined world (the
    `playing-<n>-<key>` form, so that L-G43VZPUGZADF4NJD's overwrite cannot hide a state).
- Last, the owner in play on the demo server, with the client manual updated.

**Performance surface.**
- The pane is a modal screen that runs only while open (D-KLDRXVXUNT5YLWRL). Its script's per-frame cost is read
  from the UI script's existing figures in the window run.
- A change of view distance re-aims the replica, whose work per pump is already bounded.
- A larger one within the session streams its new ring within the burst ceiling.
- A rejoin writes the walk report and a profile, the stall D-PIAEOLWOK77F3LCH accepts for a profile, once per rejoin.
- A rejoin costs a join: the session block's init stall at the new size (the table under task 4), the terrain store's
  making, and the re-stream of every chunk in the new view distance. It happens once per pane close that owes one. Its own marks in the log give its time; a measured figure of it waits
  for a run that rejoins, which the `perf:` line records as a gap if this task cannot have it.
- The keep runs on the main thread once per pane close with a change: a small write and two syncs, the file's and the
  folder's, timed in its log line. That stall is accepted for a write the player makes at most once per close, the
  reasoning D-PIAEOLWOK77F3LCH gives for a profile's write in the frame.
- The gap to measure: after a shrink, chunks held past the view distance in use stay in the block until room is
  needed. They cost the cull, not the draw, as the far plane follows the fog. The frame run at a nearer choice inside
  a larger block, against one sized for it, shows that cost. If the run cannot be had in this task, it goes in the
  `perf:` line as backlog.

### Task 6: interest-view

**Why here and not in slice told.** Its input is the session's view distance, which task 4 makes, and its wire change
is in the join this slice already reshapes. Told owns the interest's mechanism, and it is closing on its R128 run;
this task changes one input of that mechanism, not the ranking or the told wire, so told's records only take a note,
which the lead makes on main. Order: after task 4, which gives the session's view distance, and after slice told's
gate has closed on today's interest (Measurement); beside task 5 and before or after it, as neither reads the other,
and a rejoin carries the new view in its own `Join` with nothing added.

**Wire.** `Join` gains the session's view distance in metres, horizontal and vertical, as the announcement carries
the server's (task 4) and for the same reasons: content states metres, and both peers turn them into chunks by one
rule. The client sends the plan's session view distance (`client/src/visit.c`'s join, through `mork_core_join`). A
choice within the open block does not change it, as the owner ruled the interest follows the session's view
distance, and a longer one is a new session and a new `Join`. The cost: `Join` grows from no fields to 8 bytes,
once per join; `PROTOCOL_DIGEST` moves and the golden pin is re-pinned, as at task 4, and the two digest moves can
land in one re-pin if the tasks merge together. `Join`'s decode bounds the extent as the announcement's does, its
case named by value in `core/src/protocol.rs` (D-4Y4EBIKXBMFBDA77).

**Server.** `server/src/session.rs` reads the view distance from `Join`, clamps it on each axis to the server's own
(`ServerWorldContent::view_distance`), and keeps it on the seat's `Client` in `server/src/sim.rs`. A client stating
more than the server's is clamped rather than refused, as a client past its follow limit is refused the extra chunks
and stays (`server/tests/world.rs`'s past-its-limit scenario). `Sim::tell` ranks with the seat's box instead of
`world.interest`. `world.interest` goes from server content (`core/src/content/server.rs`,
`content/local/server.ts`), since a second statement of how far a player sees would disagree with the first.
`Interest` stays sized by the actor capacity (`server/src/sim.rs`, `Interest::new(content.capacity.actors)`), so no
pool changes with the view (D-PSG42SGCEEZ762OS).

**Scripted clients.** The test support's clients join before they begin a world: `ScriptedClient` holds its content
and calls the core's join (`server/tests/support/mod.rs#ScriptedClient::start_as`), and `begin_world` takes the spec
only after. So each scripted client is given its session view distance when it is started, and its `Join` carries
exactly that, before admission: the crowd's short seats `CROWD_VIEW_M` (40×24), the full-view seats and the viewer
the content's, and every seat that never begins a world (the players trial's seats, a replacement after a leave) the
view it declares, as the server tells it by that and not by what it draws. A seat's later `begin_world` takes the same
view, held by an assertion in the support, so the told interest and the followed chunks cannot disagree. The
layouts read the declared views, clamped to the server's as the server clamps them: the R128 spread horde stands
over the full-view seats' interest (`server/tests/support/world.rs`, `Layout::Spread`, which read
`world.interest`), and the circle of players in `server/tests/world.rs` that must see one another is sized by its
seats' declared view.

**What it moves.**
- The told byte ceiling holds: each client is told at most `told.bytes_per_tick` (1,536 B) a tick whatever its
  interest (D-PLHL4VJV6T22U665, `server/src/told.rs#plan`). Only the ceiling is invariant: told packs records and
  parts of varying size, so a tick that left bytes unused under today's interest can fill them with the added
  candidates, and a larger box ranks, tells, leaves untold or sheds more each tick. What the wire carries is judged by
  the busiest downlink of the measured run, not assumed.
- The server ranks more actors per client: `rank` already scans every actor each tick per client, so the added cost
  is the sort and the admission over more candidates. At the measured 128×48 the box grows on the ground from 96 to
  128 m each way, about 1.8 times the area. A player at 64×48 is told within less than today's 96 m.
- The crowd's phases at its short view (40×24) are now told within it.
- The horde's sites stand 200 m apart for an interest of 96 m (the horde milestone's PLAN.md, Sites). The seats of P256 and L512 declare their reach, and the grid grows with it: 232 m at 128. Both runs keep asserting 66 and 128 in every interest, on all three axes.
- D-JVZKFAZKHJMQBQBJ's activity tiers, which do not exist in code yet, will follow each session's interest.

**Tests.**
- `core/src/protocol.rs`: `Join`'s round trip with the view distance, and its bound named by value.
- `server/src/sim.rs` or `server/src/session.rs`'s module tests: a `Join` past the server's view distance is
  clamped; the seat's box is what `tell` ranks with.
- The world scenario: the server keeps the short crowd's seats at 40×24, read through its per-seat view distance as
  the support reads the server's other stats.
- The horde scenario (`server/tests/horde.rs`): its two players at the spawn keep their proof as it is, both told the
  identical complete horde. A new phase on the same server follows it: the two players stand with different declared
  views, and one zombie, placed by the test between the two reaches and held there, is told to the farther-seeing
  player and not to the other. No new server is started.

**Measurement.** `mise run deploy <unit> scenario-world` on the reference machine, the smallest existing run that
answers it: `world.tick`, the R128 phases' busiest downlink and their untold and shed counts at the measured view's
interest, beside the last main-line runs, recorded apart: the downlinks, the sending policy's untold and shed, and
R128's concentrated tick, which already breaches its 8 ms and has moved to the horde milestone's scale-gate slice 5
(B-IZCKTFB64LTVZQRD). The told phases' baselines move once with the interest. The anchor stays where it is: a run
outside any budget cannot be pinned (`tools/harness/src/scenarios/store.rs#pin`), and while R128's tick breaches no
run of this task is eligible, so the anchor moves only when an eligible main-line run exists, the lead's call then.
Slice told's gate closes on today's interest, at its next due `scenario-world` run, as its records require; task 3's
measured scenario comes before task 6, which measures the new interest by itself.

## Alternatives considered

- **Size every session for the largest view distance allowed,** so that every pick is taken at once. The owner ruled
  against it (2026-12-18): every join would pay the largest block, 684 MB at 184×96, whatever the player picks,
  and memory would no longer follow the choice.
- **Size for the choice and take a new block on the same connection.** This keeps the seat and the actor. The server
  still follows the old session's chunks (nothing tells `server/src/sim.rs#follow`'s table that a session ended while
  its connection stays), so it needs either a wire message to let every follow go or a bounded stream of unwants
  before the release. That is wire and server mechanism for what a leave and a join already do, and every step up
  still re-streams the world; what it saves is the seat in the gap.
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
- **The plan checking the GPU budget as well as the GPU's limit.** The static assertion already holds the largest
  store under D-CBCY4M2MH23FPM7A's 1 GiB, so a run-time check of the budget could never bind; the driver's limit can.
- **Keeping `validate_against_server` over the default only.** It would check a value nothing depends on once the
  clamp holds the server's bound.
- **A slider node for the pane.** Toggles already make a choice among content's offers. A new node kind opens the UI
  surface (D-XWZZ4ZLC54CTEBWR) for no screen that needs it.
- **The pane inside the devtools panel.** That panel exists only where content enables devtools, and a player's
  settings are not a developer tool.
- **A cap of its own for the content block beside the budget.** Two caps over one ledger state one limit twice.
- **Coarse and fog options in metres.** An option in metres means a different look at each view distance, and at a
  short one goes unused or past the edge.
- **Sizing the block for the chosen coarse option.** A finer choice would then need a rejoin too, for about 13 MB at
  128×96.
- **Rejoining on each press of a longer offer.** A player stepping through the offers would rejoin at each; the
  pane's close is the one moment the choice is settled.
- **Keeping fog's end in content.** It would be a second statement of the view distance that a run-time change makes
  disagree.
- **An unsynced keep.** It saves the two syncs but gives up the old-or-new guarantee on filesystems that reorder an
  unsynced rename, for a write made once per close.
- **Writing the view settings file on the net runtime, as the pins are.** That adds a command and an event pair for a
  write the player triggers at most once per pane close.
- **The client fails locally when nothing fits, without a decline.** The server would log nothing, and
  D-WKXBE4UQWRSC7MZS asks a failed join to leave its cause where an operator looks.

## Risks & open questions

The owner's calls are settled (sheet view-and-join, 2026-12-18): a longer pick rejoins; the memory budget is the
larger of 2 GiB and 1/8 of system memory; the base set's server sees the largest offer; the offers are 64×48, 96×64,
128×96 (the default), 160×96 and 184×96. The rejoin's caveat, that it be revised if unfeasible, is met: the rejoin
needs no wire, server or protocol change, and its client work fits within task 5 (task 5, "The rejoin"). The later
calls on the same sheet are settled too: the default ships at 128×96 and the reference machine measures at 128×48 as
host configuration; the join budget judges the first join at the configured view only; the interest follows each
session's view distance (Approach).

For the lead to record on main: D-CBCY4M2MH23FPM7A's memory share as 1/8, with its consequence on the reference
machine, 4 GiB there where it said 2 GiB, as the owner meant (2026-12-18), and its view distance and join lines
(Approach); D-KFVSEX4SLQPSYIIH's amendment (the C API's look states only the chunk); a note on D-JVZKFAZKHJMQBQBJ
that interest is the session's view distance; a note in slice told's records that `world.interest` goes with task 6,
which merges after told's gate has closed on today's interest; a backlog item, performance work, to measure a seat's
release on a 184×96 server (Task 4, Performance surface);
the slice's criterion and B-B7RWPX6ZUJP6KEZQ already name 128×96, so neither changes.

"The settings it used before (128×48)" is read as the base set's one view statement as it was, server, clients,
coarse steps and fog alike, as the files hold no other (Task 3). Its cost: the shipped server's 184×96 block and its
seat release are on no reference-machine figure (Task 4, Performance surface).

The standing join budget judges the viewer's join alone in the world scenario (the owner, join-gate; Task 3, "Which
joins the budget judges").

Risks:
- A rejoin on a full server can lose the seat in the gap; the visit then fails with the full server's line and Retry,
  and the pane has said beforehand that the pick rejoins.
- A rejoin drops a fall's speed; the granted movement mode is asked for again once placed. Other players see the
  character leave and return.
- The rejoin's line on the joining screen is a placeholder until the owner words it.
- 184×96 and 160×96 are outside every frame run; a player who picks them plays unmeasured until a trial rung covers
  them.
- The default the owner plays, 128×96, is measured by no standing run: the measured runs judge 128×48. Its frame
  figures are task 3's runs (`trial-view-128-up-96`, and gpu-terrain at 96 % of its budget on the base visit before
  the measured tree existed), and its join of 5.7 s is past the budget, which no longer judges it.
- A deploy path that forgot the selection ships a bundle of the shipped view; its measuring runs are refused on the
  reference machine (Task 3), so the slip costs a run, not a wrong figure.
- The digest moves with the announcement and the new decline. Every older build declines the newer one, including the
  owner's client against a demo server built from another commit. That is expected, but the demo and the client must
  be built from the same commit.
- The shipped server's block grows with its view distance of 184×96 and the shipped clients' sessions with task 3's
  default; the measured runs read the measured tree, so their memory baselines do not move with either, and a move
  there is a regression to chase.
- The `no_view_distance_fits` decline's words are a placeholder until the owner words it, with the other declines
  (`content/local/declines.ts`).
- Whether a smaller choice should let chunks past it go at once, rather than keeping them as hysteresis, depends on
  the cull's cost measured above. Keeping them follows D-KFVSEX4SLQPSYIIH's room, and changing that is not in this
  slice.
- D-VZPQDJVWHHPG62Y5's refs name `client/src/devtools_keys.c`; the rename leaves them for the lead to update on main.
