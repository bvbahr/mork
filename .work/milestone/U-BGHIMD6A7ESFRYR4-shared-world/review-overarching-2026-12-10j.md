# Overarching review 32 (2026-12-10), range 49db2448..afaeb58c

Scope: task/hand (0cf3d42c), slice/test-shape step 2 (a98ece9c), task/grid-gpu (3b394206), and the records around them. The range also holds a fourth code merge the brief did not name, task/step-ease (4321fceb), plus fix/review-31, cache's finalize and perf-hud's design; they were read where they touch the three. Main moved once during the review (a2436b29 opens task/deploy-bundle-identity from B-H7KKFYFX45U4RXGY, records only); it is outside this range.

Read-only: nothing was built, run or measured. Every finding was checked by reading the code and records at the lines cited.

## Proposed dispositions
- **1:** direct fix on a small branch (a defect on main, so the pull rule lets it start now).
- **2, 3:** record edits on main by the lead.
- **4:** perf-hud's own DESIGN edit before its task 4; README line fixed directly; the key-name and key-clash questions noted on B-VXMLRC5DXCKQLQL7.
- **5, 6, 8:** direct doc and comment edits; 6's rename is a backlog item, or an owner call if `remote_easing` is to stay.
- **7:** one backlog item.
- **8 (review route):** owner call.

## Findings

### 1. Must — A key pressed while no content is held dereferences a null pointer
- **Check:** 3 — code against itself; PILLARS, "The core's C API is a contract".
- **Evidence:** `client/src/window_main.c:379-388` (`hand_event`), `:612-626` (`event`); `client/src/launch.c:433-440`, `:449`, `:461-465` (`host_hold_content`); `client/src/visit.c:58-67` (`visit_retry`), `:118-140`; `capi/src/state.rs:1207-1208` (connect needs no content held); `content/ui/base.luau:111-112`; `client/src/ui_window.c:297-304`; `client/src/ui_render.c:211-213`.
- **Wrong side:** the code, new with task/hand. `hand_event` reads `app.host.content->kit_slots` on every non-repeat key-down the UI does not take, whichever key it is. `host_hold_content` releases the held content and sets `host->content = nullptr` before it sizes and loads the server's, and returns false with it still null when either fails. The UI takes events only while an enabled button is drawn.
- **Failure scenario:** a join is declined at its content stage (a missing asset pack, an unusable payload). The declined screen offers Retry. Retry begins a new visit; connect needs no content, so the client sits on the "connecting" screen, which has no button, with `host.content` null until that visit's own content stage. Any key pressed then (W, 1, anything) crashes the windowed client. The same holes: the frames between a failed hold and the declined screen's first render, a start that failed in `host_open` before the not-started screen renders, and any UI mod whose screen draws no button.
- **Also:** the kit bound is judged twice. `hand_event` filters by the content held at the key press, which before the join is the client's own kit, not the joined world's; `walk_step` (`client/src/walk.c:105-109`) then judges again by the joined kit at send, and is the only one that is right.
- **Suggested fix:** `hand_event` maps the key to a slot among `MORK_MAX_KIT_SLOTS` without reading content, and `walk_step` stays the one judge (it runs only once the player is in the world, where content is held). `kit_key_slot` then needs no `kit_slots` argument, or keeps it for `walk_step`'s use. A unit check or a client-test visit should cover a key-down with no content held.

### 2. Should — Three decisions state test-shape's end state as today's
- **Check:** 1 — code against records.
- **Evidence:** D-CBCY4M2MH23FPM7A (Decision's measurement paragraph; Consequences: "Both counters are `world` figures judged on the reference machine, not suite assertions"); D-4DCUEZRCVRYPM5K4 Consequences ("with the ledger of server tests"); D-XZPKTZAKR3B25SHE Consequences ("How to add a test is AGENTS.md's", "The release limits leave the debug suite"); `server/tests/support/mod.rs:1138-1148`; `.config/wall-windows.txt` (the "4a, then 6" block); `scripts/bundle-run.sh:19,25`; `AGENTS.md`; test-shape `PLAN.md` steps 3 to 6, all unticked.
- **Wrong side:** the records' tense. Step 1 wrote the amendments as facts, and only step 2 has landed. Today `assert_tick_budget` still asserts `load_overruns == 0` and `missed_ticks == 0` in the suite; `bench` is still a measured run; allocation tests still use the wall spans step 4b removes; there is no ledger `server/tests/servers.txt`; AGENTS.md has no "Adding a test" section.
- **Failure scenario:** an agent debugging a `missed_ticks` suite failure reads D-CBCY, concludes the suite cannot assert it, and treats the failure as a stale binary or deletes the assertion as contradicting an accepted decision.
- **Suggested fix:** in each amended sentence, say which test-shape step makes it true and cue `.config/wall-windows.txt` as what still stands until then; or one line in D-XZPK's Consequences saying the decision is delivered stepwise by U-ZNOMEY6DKQTPHO2G and the amended decisions describe the state after its step 6. The slice's close then removes that line.

### 3. Should — Closed grid-gpu left its backlog item cited as open in five records
- **Check:** 2 — records against each other.
- **Evidence:** B-WW25B7AYDF52GNDP is deleted (4e82eab7), yet cited by D-DM4OXZNMGQ7R2LQA:27 ("Seven carriers sit at the budgets rather than inside them; making a view-covering grid cheaper on the GPU is B-WW25…"); night `PLAN.md:26` and `:124`; night `DESIGN.md:656` ("is still open, B-WW25…"); `tracer-night.md:10` ("has to come before that milestone"). Night `STATE.md`'s own Log says grid-gpu closed with seven carriers inside the budgets (D-U7L7SO3U36QOEKYE). Separately, B-5ZGZAWETLHGSLQQG:13 still says "The join's deadline is B-NQ3YZEI32CKFWL4S's", the item review 31 dropped as delivered.
- **Wrong side:** the older records. D-DM4O's consequence is now false as well as dangling: the follow-up was delivered.
- **Suggested fix:** D-DM4O's consequence becomes "met by D-U7L7SO3U36QOEKYE". Night PLAN and DESIGN cue that decision in place of the item. The tracer note keeps its lesson and gains the outcome. B-5ZGZ cites D-KYR4DJWGXA6T6D4N. Night STATE's glow-shade Evidence line may stay as history, since the Log carries the closure.

### 4. Should — perf-hud's design adds keys the way hand just stopped doing it
- **Check:** 3 — one way of doing one thing; PILLARS, "Content holds the values".
- **Evidence:** perf-hud `DESIGN.md:105-106` ("The keys sit in the C table the walk's keys are in (`window_main.c`), as every key the client has today is there") and `:167` ("keys as content: every key is in C today, and moving them is its own change"); `core/src/content/keys.rs`; `core/src/content/client.rs:245-275` (`controls.kit_slot_keys`); `content/local/client.libsonnet:21`; `README.md:32`; B-VXMLRC5DXCKQLQL7.
- **Wrong side:** perf-hud's DESIGN, written and merged (2cc113dd) before hand (0cf3d42c). Both premises are now false: the kit keys are content, through a named-key mechanism hand's Harvest calls the generic one. Built as designed, perf-hud's task 4 puts two more bindings in C beside a content mechanism that exists for exactly this.
- **Related gaps to settle with it:**
  - `key_code` names only digits and capital letters, so a function key, the usual home of a debug toggle, cannot be named.
  - Content cannot see the C table, so `kit_slot_keys: ["W"]` loads and W then both walks and wields. Nothing checks a content key against the hard-coded ones until B-VXML moves them.
  - `README.md:32` tells a player all keys are mapped in `window_main.c`.
- **Suggested fix:** perf-hud's DESIGN is revised before task 4: its keys go in `controls`, with `key_code` grown by the names it needs; whether that is in the slice's scope is one more question for its open sheet. README names both places. B-VXML's notes gain the mechanism and the clash.

### 5. Nit — "The one limit" on wall time is one of four
- **Check:** 3 and 4.
- **Evidence:** `test-support/src/wall.rs:1-4` and `:9-14` ("the one limit it puts on wall time is `HANG_GUARD`"; "a guard of 20 s aborted the join among seven idle players on CI"); `server/tests/scenarios/inputs.rs:15-16` (`PATIENCE` 20 s, three waits marked `// wall: guard`, doc still says "the step limit"); `core/src/net/server.rs:420,448-449` and `core/src/net/tls.rs:269` (`IDLE` 5 s, marked guard); `client/src/ui_test_main.c:44-52` (10 s); `.config/nextest.toml` ("each step of a scenario gives up on its own well within" the 120 s termination, with a 60 s guard a wait).
- **Wrong side:** mostly the prose. The design's inventory kept these values on purpose, but `wall.rs` claims one limit, inputs.rs names a constant that was renamed, and two consecutive slow waits no longer fit "well within" nextest's two minutes, so a hang after a slow first minute is ended by nextest without the guard's progress line.
- **Suggested fix:** inputs.rs's waits take `HANG_GUARD` (its 20 s is the value the module's own doc records as too short for a join under load) or its doc says why shorter is safe; `wall.rs` says "the default limit"; nextest's comment gives the real relation.

### 6. Nit — The own actor's step time lives in a record named for the others
- **Check:** 3 — one word for one thing (D-WBK5FRXWG7ZVCJJW).
- **Evidence:** `core/src/content/client.rs:205-225` (`MorkRemoteEasing::step_ms`: "the player's own actor seen from its eyes"); `content/local/client.libsonnet:15`.
- **Wrong side:** the name. `remote_easing` already stretched to the own actor seen from outside; with step-ease it also holds a value that applies only to the own actor seen from its eyes, the one case that is not remote in any sense.
- **Suggested fix:** a backlog item to rename the record (`actor_easing`, say) at step-ease's close, when `step_ms` is settled by the owner's feel call; breaking content is allowed.

### 7. Nit — Nothing holds the draw order that D-U7L7 rests on
- **Check:** test gaps.
- **Evidence:** `client/src/terrain.c:491-541` (`list_seen`); `client/src/window_main.c:450-460` (`draw_world`); `client/src/terrain.c:317-322`; D-U7L7SO3U36QOEKYE.
- **Wrong side:** neither; a gap. The ring count, its clamp at `TERRAIN_RINGS - 1` and the two-pass placement are pure logic with no check, where `kit_keys.c` got a unit check for five lines. The ordering, the actors-first pass and the strict depth test show in no test and no judged run: the picture is the same either way, so a later change that undoes any of the three passes CI and loses the saving silently until night's task 7 measures seven carriers.
- **Suggested fix:** one backlog item: `list_seen`'s bucketing split so `unit-test` can check that every seen page is listed once and rings never decrease; and the seven-carrier view named in night task 7's measured run as the figure that guards D-U7L7.

### 8. Nit — AGENTS.md's Drive no longer describes how this range was reviewed or counted
- **Check:** 4 — docs against practice.
- **Evidence:** `AGENTS.md:26-31` (every review runs through `pi` with the review model the host's `CLAUDE.local.md` sets) and `:47-48` (each merge logs "merge n of 3 since the review at <commit>"); hand `STATE.md:66` and test-shape `STATE.md:88` ("review (fable)"); this host's `CLAUDE.local.md` sets no review model; project `STATE.md:321-324`.
- **Wrong side:** an owner call for the first half: the tracked rule says pi, the host's untracked instructions say a Fable subagent, and all three merges and this review followed the latter. For the second half the log is wrong: hand's and test-shape's merges carry no count, grid-gpu's says "since the review at 2cc113dd's era" (perf-hud's merge, not review 31's commit), and with step-ease this review covers four code merges, not three.
- **Suggested fix:** the owner says which review route is the rule and AGENTS.md states it; the lead counts each merge as it lands.

## Holding
- **All six cornerstones were read against the range.** Static allocation: terrain's two new lists are sized from the page count at init and freed at shutdown; the pilot's queue and the kit table are unchanged in size; nothing new allocates per frame or per tick. Determinism: a hand applies at the tick boundary in input order, folds and stalls included. The server stays the authority for the hand, which no client has to know. The client still never parses content: key names become codes in the core, and a static assertion in `window_main.c` ties them to sokol's.
- **Hand's protocol change is complete across the tree.** Every `Message::Input` and `net::server::Input` site carries the field; the wire pin moved; the C API and the server check the same bound from the same content (`items.kit_slots`); `Kits::wield` asserts what the session judged. Nothing merged after it sends an input another way.
- **Content holds the new values:** `kit_slot_keys`, `step_ms`, the test pack's kit, the glow-hand set. The new literals are named limits of a mechanism (`MAX_STEP_EASE_MS`, `WALK_ROUNDING_METRES`, `TERRAIN_RINGS` derived from the world's height, which `core/src/content/view.rs:21` and `reach.rs:26-27` do bound fog and view distance by, as terrain.h claims).
- **The wall check covers what it says:** test folders, `#[cfg(test)]` items, the modules they declare, and the C test sources; the tree uses no `cfg(all(test, …))` form that would escape its reader. Hand's new night test uses `HANG_GUARD`.
- **D-U7L7's refs resolve and its claims match the code:** actors first, rings nearest first, strict depth, one opaque pipeline besides the actors' in the world pass. Both new learnings cite code that exists.
- **Hand's seven Harvest candidates are unpromoted** because the task is held for the owner's play, as the process allows; they include the protocol's choice-not-state rule, which today lives only in that unit's document and the code's comments.
- **Not judged here:** the suite's time on the build host, which PILLARS has the lead run at each overarching review.

**Findings: 1 Must, 3 Should, 4 Nit.**

## Dispositions (lead, 2026-12-10)

- 1 (Must): direct fix on fix/review-32: `hand_event` maps a key to a slot without reading content; `walk_step` stays the single judge of the kit's bound; a test of a key with no content held.
- 2, 3: record edits on fix/review-32; each amended sentence names the test-shape step that makes it true; B-WW25B7AYDF52GNDP's citations point at D-U7L7SO3U36QOEKYE; B-5ZGZAWETLHGSLQQG's dropped reference removed.
- 4: perf-hud's DESIGN is revised on its branch (sent to its worker with the owner's answers: both keys content beside `kit_slot_keys`); README.md:32 fixed on fix/review-32; the function-key names and the content-against-fixed-keys clash noted on B-VXMLRC5DXCKQLQL7.
- 5: direct edits on fix/review-32.
- 6: a Harvest line on task/step-ease (rename at its close).
- 7: backlog on fix/review-32.
- 8: the merge count is fixed here: this review covers hand, step-ease, test-shape step 2 and grid-gpu; the next review is due three code merges after a merge of fix/review-32. The review route (fable subagents while `pi` is broken, against AGENTS.md's `pi`) goes to the owner on a sheet. The suite's time on the build host waits on task/suite-stamp's powersave run (owner).
