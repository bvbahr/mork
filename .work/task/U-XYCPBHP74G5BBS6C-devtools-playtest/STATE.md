---
phase: finalize
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'The playtest set, content/sets/playtest.content.ts, is an overlay of the base set that changes only the client''s devtools.enabled (false) and the server''s devtools.grant (nobody), so its shared content, and with it its full digest, is the base set''s (a core test over the compiled base and playtest sets: equal shared identities, its ClientContent and ServerConfig equal to the base''s with only those two values changed; failing first because the set does not exist)'
  - The server prints its grant among its start lines, `devtools grant <word>`, in the word its content names the grant by (a core test that every grant DevtoolsGrant::all() lists reads back from its word as that grant; window-ui finds `devtools grant everyone` in the base server's log and `devtools grant nobody` in the playtest server's)
  - 'The client, windowed and headless, prints `client: build <id>, devtools <on|off>` once it has read its own content and before any join, the build id being the core''s stamp, which the client takes through mork_core_build_id (capi test the_build_id_crosses_whole_or_not_at_all and a visit_log_test.c test of the line both ways, each failing first; window-ui finds `devtools on` in a client''s log)'
  - 'window-ui''s changed-key phase serves the playtest set: a client whose own content has the panel on joins it and is denied flight (the panel says not granted, no `devtools:` ask, no `movement: mode fly`), and the devtools-denied set is gone, as the playtest set says what it said'
  - '`mise run bundle --content playtest` writes mork-bundle-<name>-playtest.tar.gz whose default content folder is the compiled playtest set, and a server started in it with no --content prints `devtools grant nobody` (the run''s log in Evidence); bare `mise run bundle` is unchanged; a set the checkout does not hold is refused before anything is built (measure-test.sh cases on its stand-in checkout: --content playtest writes mork-bundle-deploy-test-playtest.tar.gz and hands bundle.sh the set, failing first; bare keeps mork-bundle-deploy-test.tar.gz; an unknown set is refused naming it, with no line added to the stand-in build''s call log)'
  - README's devtools bullet says the playtest set has the panel off and grants nobody, that a server says its grant among its start lines, and that `mise run bundle --content playtest` ships it; the option's usage is in bundle-archive.sh's header and the bundle task's description
  - check, analysis and test pass on the branch tip (CI linux, windows and windows-run)
---

# task/devtools-playtest

## Purpose
A playtest needs a server on which no player flies or passes through walls, and a client whose devtools panel is off, without a second build: the owner chose that a flavour is a content set (`playtest-flavour`) and that debug mode covers the panel only (`debug-reach`). This task makes that set, makes each run say which flavour it is, and lets a bundle ship it.

## Scope
In:
- the playtest set, an overlay of the base set: the client's panel off, the server's grant to nobody;
- the server's start line naming its grant, and the client's start line naming its build and its devtools switch;
- window-ui's denied phase served by the playtest set, which takes the place of the devtools-denied set;
- a bundle option that ships a named set as the bundle's default content, the playtest set being the case it is for.

Out:
- a player-facing playtest package, Windows included (slice Scope, Out);
- the base content's BETA flip, which is the milestone the owner names BETA;
- the admins grant (task 4 of the slice's PLAN.md);
- the bundle option in deploy, whose runs name their sets themselves, and in the size trend, which records the base bundle only;
- anything F3 and F9 do: they stay in every flavour (`debug-reach`).

## Context & constraints
- The slice's DESIGN.md, "Debug mode, the playtest flavour and BETA", is the design this task builds; its decisions D-TCYKJKATCXJSE3NR (the grant is judged before the kind, so a server that grants nobody says not granted whatever the kind) and D-O6BDOCIVQ4Z5N5CU (a character re-enters walking at every join, so moving a server to the playtest set withdraws flight at the next join) already hold.
- A set is an overlay stating only what it changes (D-AMIDXHPWYNKEHYTE, D-WCWESEXMPEBP7WGG); `client.json` and `server.json` are local files, outside both content identities (D-2SMYAVH65PNJUJ37), which is what lets a base client join a playtest server.
- A build id is told, never judged, and logged by both ends (D-SD7M4DRPYS7VCG7N). The client today logs only the server's build (`client/src/visit.c#log_server`); its own build id is not exposed through the C API (`capi/src/profile.rs` reads `BUILD_ID` inside the core), so the client's start line needs it from the core.
- A bundle ships what a built checkout holds, by rule (D-PWALBU6IOERJVPIA): every set under `out/content` whichever is the default, and the binaries unchanged. The size trend reads an archive named `mork-bundle-<name>` only (`tools/harness/src/sizes.rs`).
- Adding a test (AGENTS.md, D-XZPKTZAKR3B25SHE): module tests first; the server phase extends window-ui's existing denied phase rather than starting a server of its own.
- Files the sibling task devtools-noclip may touch too: `README.md` (the devtools bullet), `tools/harness/src/run/window_ui.rs` (if its panel shots grow a tool), `capi/src/ffi.rs` and the C API's digest. This task does not touch `content/local/client.ts` or `server/src/devtools.rs`, which noclip changes; the playtest overlay changes only `enabled` and `grant`, so a tool noclip adds reaches the playtest set unchanged and is denied there by the same grant.

Owner item, not blocking: F12 with the panel off stays silent (DESIGN.md, Risks), the design's default, agreed by design review 1; the owner may overturn it on a sheet.

## Next
The coder's brief from DESIGN.md's test plan, in its order.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Fail-first runs (each test written, run on the unchanged code, then the code):
- `the_playtest_set_is_the_base_with_its_devtools_off` (core): panicked `…/content/playtest is not compiled`; passes once `content/sets/playtest.content.ts` exists (identity equal, `ClientContent` equal to the base's with the panel off, `ServerConfig` equal to the base's with the grant `Nobody`).
- `each_grant_is_named_by_the_word_content_says_it_by` (core): no `DevtoolsGrant::all`/`word` (compile error E0599); passes with them. The server prints `devtools grant <word>` after its `build` line.
- `the_build_id_crosses_whole_or_not_at_all` (capi): no `mork_core_build_id`, no `identity::build_id_text` (compile errors E0432/E0425); passes with the call and the accessor, `profile.rs` using the accessor.
- `check_client_line` (`visit_log_test.c`): `visit_log_client` undeclared (compile error in `mise run build`); `unit-test: 1573 checks, 0 failed` once `visit_log_client` is written and printed from `settings_load`.
- `measure-test.sh` bundle cases (stand-in checkout, whose stand-in `build.sh` and `bundle.sh` log their calls): run on the unchanged scripts it failed twice, `bundle-archive.sh --content playtest` and `--content no-such-set` both answering `usage: bundle-archive.sh`; with `--content` in `bundle-archive.sh`, `bundle.sh` taking the set and `content_source` in `env.sh`, the glue exits 0: `--content playtest` writes `mork-bundle-deploy-test-playtest.tar.gz` and hands `bundle.sh` `playtest`, bare still writes `mork-bundle-deploy-test.tar.gz` and hands none, `--content no-such-set` exits nonzero naming it and the build's call log gained no line.
- By hand, `mise run bundle --content playtest` wrote `mork-bundle-6c3e45c9cb-d1c1a014-playtest.tar.gz` (63M; the id is the build of the tree before this commit); unpacked, `out/cargo/release/mork-server --listen 127.0.0.1:0 --data <folder>` in the bundle's folder with no `--content` printed:
  ```
  key f8ac7f1a 2dc0d053 68667eda 86c11e54 c080c4b7 442c4f1e c3d15a27 b8faafa2
  build 6c3e45c9cb-d1c1a014 content 0x28800d06b65b10d9 (6973 bytes)
  devtools grant nobody
  block 44278117 bytes
  checkpoint paths 166 bytes in addition to the capacity block
  listening 127.0.0.1:39182
  ```
- The size trend refuses an archive by its name: `sizes.rs`'s own test (`refused(... "is not named mork-bundle-9876543210 ...")` and the renamed `mork-bundle-other.tar.gz` case, `tools/harness/src/sizes.rs`) holds the `stem != mork-bundle-{name}` check, which the `-playtest` suffix trips. A hand `mise run sizes bundle` of the playtest archive was refused earlier for the tree's uncommitted changes instead, so it shows nothing of the name.
- Suite on the branch tip f671a611, build host, unmeasured: `mise run check` 14 s of 60 s; `mise run analysis` 25 s of 60 s; `mise run test` exit 0, 251 s wall, "the suite took 107 s of its 151 s budget", time not judged (unmeasured); unit-test 1573 checks, ui-test 628, window-ui all ok. CI run 49614396148 (workflow_dispatch): linux, windows, windows-run all success.
- window-ui fail-first (code review 1), in a scratch worktree at 6c3e45c9 holding only this branch's `window_ui.rs` and the playtest set (no start lines yet): `harness run window-ui` failed with `FAIL: the base server did not say it grants its devtools to everyone:`, then `FAIL: the server is not trusted`; the scratch worktree and its branch are removed.
- window-ui, on the branch: `harness run window-ui` passes with the playtest set, `devtools grant everyone` in the base server's log, `devtools grant nobody` in the playtest server's, and `client: build <id>, devtools on` in the forget client's.
- Squash-merged on main after code review 1 (merge, no Must; fixes in 71500411). Merged result: check and analysis pass; suite 89 s of 151 (third run: the first lost the playtest set to a concurrent stale content compile, the second hit measure-test's --harness-build case reading the loaded host's CPU, both outside this change). Branch CI 49635143592 green.

## Harvest
- [x] decision: a set per purpose, not two that say one thing: window-ui's denied phase serves the playtest set, and devtools-denied is removed (D-3FEZPBQONTSKVVGR)
- [x] decision: a bundle's default content is a named set, base unless asked; its archive is named for a set other than base, and its provenance stays the build's (a run says its content in its own start lines) (D-CW545YD5RRQXZVC7)
- [x] learning: D-SD7M4DRPYS7VCG7N says both ends log the build id, while the client logged only the server's until this task; the lead checks the record's wording against the code (L-5IBUCLRMEBEAQX35; D-SD7M4DRPYS7VCG7N's refs name the one conversion, the C call and the client's line)
- [x] perf: no performance surface: one start line on each side and a bundle option; no frame, tick or wire cost (closing commit)

## Log
- 2026-12-15 initialized
- 2026-12-15 scope, criteria and design written
- 2026-12-15 design review 1: code it, no Must; Shoulds 1-6 and the nits applied (the C API call spelled out, the formatter in visit_log.c, "changes only" asserted whole, a positive bundle case, README, the grants enumerated); F12 kept silent
- 2026-12-15 phase initialize → execute
- 2026-12-15 squash-merged on main as 12c924c7
- 2026-12-15 phase execute → finalize
- 2026-12-15 verified: all seven criteria hold against Evidence; F12's silence with the panel off stays the owner's to overturn (a reviewed default, not a criterion)
