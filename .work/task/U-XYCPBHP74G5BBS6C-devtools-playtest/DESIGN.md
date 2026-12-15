# Design

## Problem
The tracer built both switches of debug mode (the client's `devtools.enabled`, the server's `devtools.grant`) and the base content has both on. What is missing is the flavour that has them off, a way for a run to say which flavour it is, and a way to hand someone that flavour. Today:
- The only set with the grant off is `content/sets/devtools-denied.content.ts`, a test fixture that keeps the client's panel on so that window-ui can see the denial drawn. It is a playtest server in all but name and in its client half.
- The server's start lines (`server/src/main.rs#main`: `key`, `build … content …`, `block`, `listening`) say nothing of its grant, so a log cannot tell a playtest server from a building one.
- The client prints no line of its own build at all; it logs the server's build at the join (`client/src/visit.c#log_server`). Its build id lives in the core (`core/src/identity/build_id.rs`), read only by the profile writer (`capi/src/profile.rs`).
- A bundle's default content folder, which the binaries read when no `--content` is given, is always the base set (`scripts/bundle.sh`), and `bundle-archive.sh` takes no argument.

## Approach

### The playtest set (content)
`content/sets/playtest.content.ts` is `change(base, …)` with two values: `client.json` `devtools.enabled: false` and `server.json` `devtools.grant: 'nobody'`, with a comment saying why a playtest has each off. Both are local files, so the set's shared content is the base's byte for byte and a base client joins a playtest server (D-2SMYAVH65PNJUJ37); the server's grant, not the client's switch, is what stops a client that runs its own content from flying. Everything a playtest differs in is content; nothing in the code knows the word "playtest".

The devtools-denied set goes. Its server half is the playtest set's, and its client half is never read: in window-ui the denied visit's client runs `short-view-distance`, its own content, and the server sends only shared content. Two sets saying one thing would drift; one set used by the test and by playtesters is tested in the shape it ships.

### The start lines (code)
- **Server**: after its `build … content …` line, `devtools grant <word>`, where the word is the one content names the grant by (`everyone`, `nobody`). The word lives once, on `DevtoolsGrant` in `core/src/content/server.rs`, beside the serde names it must equal, as `Decline::name` does (`core/src/protocol.rs`), and a test holds the two together, so the line and the content cannot name a grant two ways (D-WBK5FRXWG7ZVCJJW). The grants are enumerated by a `const fn all()` (or an exhaustive match), as `StartFailure::all` does (`core/src/content/start_failures.rs`), so the admins grant (task 4) cannot be added without its word. The line is in the server's own start lines because that is where a server says what it is; an operator reading a demo or playtest log sees it before `listening`, which the harness waits for, so the line is in the log when window-ui reads it.
- **Client**: `client: build <id>, devtools <on|off>`, printed once by `client/src/launch.c#settings_load`, the one place both clients (windowed and headless) read their own content, before any join. Its shape mirrors the `server: build …` line the client already logs, so a client's log names both ends' builds alike. The client never works out a build id itself (D-SD7M4DRPYS7VCG7N: worked out in one place):
  - the core gains one accessor for the build id as text (for example `identity::build_id_text()`), and `capi/src/profile.rs`'s own conversion switches to it, so the conversion exists once;
  - the C API gains `mork_core_build_id(char *out, size_t capacity)`, shaped as `mork_core_player_folder` is: no handle, `panic_hook::install()` first, no agreed digest needed (the rule beside `ffi.rs`'s digest note, whose sentence naming the folder calls names this call too), `#[must_use]`, and `BadArgument` with nothing written when `out` is null or `capacity` is below `MORK_BUILD_ID_BYTES` (already exported, `capi/src/settings.rs`); the C side passes `char id[MORK_BUILD_ID_BYTES]`;
  - the line is formatted by a function in `client/src/visit_log.c`, which both the headless client (`headless_sources`) and the unit tests (`unit_tested_sources`) link (`scripts/build.sh`), and tested in `visit_log_test.c`; a new file would have to join three source lists and the other-digest client.

  `MorkSettings` is not the home for the build id: it is the client's local content, and a build id is a constant of the build.

### The scenario phase (test, extending what exists)
window-ui's `phase_changed_and_forget` serves the playtest set where it served devtools-denied. Its forget client already runs base shared content with its own panel on, opens the panel, finds flight not granted and never flies: that is "a client running the base content is denied flight by a playtest server", with the client's switch on, the strongest case. The phase adds three reads of logs it already has: the playtest server's log holds `devtools grant nobody`, the trusted phase's base server's log holds `devtools grant everyone`, and the forget client's log holds `client: build …, devtools on`. No new server or client starts, so `server/tests/servers.txt` gains nothing. `Context::devtools_denied` and the guard argument `denied_server` are renamed for the playtest set.

### The bundle option (scripts)
`mise run bundle --content <set>`: the task passes its arguments to `scripts/bundle-archive.sh`, which takes `--content <set>` (base when absent), checks before it builds that the checkout holds that set's source, and passes the set to `scripts/bundle.sh <identity> [<set>]`, which copies `content_dir <set>` to the bundle's `content/` where it copies the base today. `out/content` still holds every set, by rule (D-PWALBU6IOERJVPIA). An archive of a set other than base is named `mork-bundle-<name>-<set>` (and unpacks to that folder), so it never overwrites the base archive of the same build, and the size trend, which refuses an archive not named `mork-bundle-<name>`, never records it as the build's bundle. The provenance stays the build's identity and its binaries' checksums: a build id names code (D-SD7M4DRPYS7VCG7N), and what content a run used is said by that run's own start lines and the server's content digest. Deploy keeps calling `bundle.sh` with no set.

The early check exists because a misspelt set would otherwise fail only after the build, minutes later, at `content_dir`. Where a set's source lives is written once in `scripts/env.sh` beside `content_dir`; the compile stays the authority on whether a set is good.

The option's usage goes in the header of `bundle-archive.sh` and in `mise-tasks/bundle`'s description, and README's devtools bullet gains one sentence: the playtest set has the panel off and grants nobody, a server says `devtools grant <word>` among its start lines, and `mise run bundle --content playtest` ships it.

### What is content and what is code
- Content (moddable): that a playtest has the panel off and grants nobody; the set's name; the base content's values (on until BETA).
- Code (logic): the grant's word and its line, the client's line and where it is printed, the build id's way out of the core, the bundle's choice of default content and the archive's name.
- Docs: README's devtools bullet and the bundle's usage.

## Test plan (test-first, in this order)
1. Core, module test (fails first: no compiled `playtest` set): `the_playtest_set_is_the_base_with_its_devtools_off` in `core/src/content` tests, reading the compiled base and playtest sets through `mork_test_support::content::compiled`: equal shared content identity (full and structural); the playtest set's `ClientContent` equal to the base's with `devtools.enabled` set to false, and its `ServerConfig` equal to the base's with `devtools.grant` set to `Nobody` (both derive `PartialEq`), so "changes only" is what is asserted, not two fields. Then write the set.
2. Core, module test (fails first: no word, no `all()`): every grant `DevtoolsGrant::all()` lists reads back from its word as content (`ServerDevtoolsContent` parsed from `{"grant": "<word>"}`), so the line and the content agree; then the word and the server's line.
3. C API test (fails first: no call): `the_build_id_crosses_whole_or_not_at_all` in `capi/tests/c_api.rs`, as the player-folder test there: a null `out` and a short capacity give `BadArgument` and leave the buffer untouched, a full one gets the core's build id text. Then the core accessor, `profile.rs` switched to it, and the call.
4. Client unit test in `visit_log_test.c` (fails first: no formatter): the start line for a build id with the switch on and off; then the formatter in `visit_log.c` and the print in `settings_load`.
5. window-ui (fails first once the set is swapped in and the asserts added, until the lines exist): the changed-key phase served by `playtest`, the three log reads; then remove `devtools-denied.content.ts` and rename its field and guard argument.
6. measure-test.sh, on its stand-in checkout (the deploy cases'), whose stand-in `build.sh` appends to a call log:
   - positive, the real fail-first (today `bundle-archive.sh` refuses every argument with its usage): with a stand-in `content/sets/playtest.content.ts`, `bundle-archive.sh --content playtest` writes `mork-bundle-deploy-test-playtest.tar.gz` and the stand-in `bundle.sh` receives `playtest` as its second argument; bare, it still writes `mork-bundle-deploy-test.tar.gz` and passes no set;
   - refusal: `bundle-archive.sh --content no-such-set` exits nonzero naming the set, and the build's call log gained no line.

   Then the option through `bundle-archive.sh` and `bundle.sh`.
7. By hand, for Evidence: `mise run bundle --content playtest`, unpack, start `out/cargo/release/mork-server` in the bundle's folder with no `--content`, and keep its start lines; `mise run sizes bundle <that archive>` refused for its name.

## Alternatives considered
- **Keep devtools-denied beside the playtest set**: one more set to keep equal by hand, and the playtest set would be tested nowhere; lost.
- **A playtest phase of its own** (a new server and client in window-ui, or a Rust scenario on the playtest set): a server start that the existing denied phase already makes, against AGENTS.md's Adding a test; and the Rust walk scenario runs on the test pack, whose server content is not the playtest set's. Lost.
- **The switch in the provenance, or a `content` line there**: the provenance names the build; a stamp reading it would start to depend on content it does not judge. The archive's name tells a person; the start lines tell a log. Lost.
- **An environment variable for the bundle's set**: a run's choice belongs on its command line, which mise passes through, not in an environment a host config may also set (L-K3FEC5WH6R4XQPTT). Lost.
- **Printing the client's line from the core**: the client prints its own start lines; the core only supplies the build id, as it supplies the settings. Lost.
- **A client start line that names its content digest too**: useful, but the client's content identity is known only after the content seed, a later step; the brief asks for the switch beside the build. Left for when a log needs it.

## Risks & open questions
- The client's new line comes early in every client log, among the start marks; a reader that takes a log's early lines by position would break. The harness reads lines by prefix (`tools/harness/src/frames.rs`, `tools/harness/src/run/window_ui.rs`), so none is known; the suite will show one.
- A new C API call meets a parallel change to the C API (noclip) only as text in `capi/src/ffi.rs` and `capi/tests/c_api.rs` (its import list): the header and its digest are generated, never committed, and rebuilt. Whichever task merges second rebases.
- The early check of the set's source sees a set that then fails to compile as present; the compile, in `bundle.sh`, then fails the bundle with the set's own error, which is the authority.
- If noclip changes window-ui's forget visit (its clicks or shots), the two edits meet in `tools/harness/src/run/window_ui.rs`; this task changes only the set the changed phase serves and adds log reads.
- F12 with the panel off does nothing and says nothing. Kept silent (design review 1 agreed): the client's `devtools off` start line tells a developer reading a log why, and a note on F12 would advertise the tools to the playtesters a playtest flavour hides them from; a note wanted later would be content words the Luau script shows, not a C path. The owner may overturn it on a sheet (STATE.md).
