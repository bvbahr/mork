# Design

## Problem
The owner directed that mork's content moves off Jsonnet (D-WCWESEXMPEBP7WGG). Content is to be designed and built in TypeScript, and the game, server and client alike, still reads only JSON. Today 69 Jsonnet sources (43 sets and 26 libraries, about 1,100 lines at the design's first count) under `content/` (sets, packs, lib, local, shared, `packs.libsonnet`) are compiled by the Rust tool `mork-content`. It does three things:
- evaluates each set with rsjsonnet (`tools/content/src/lib.rs#compile`);
- validates the result through the core's own loads (`#validate`);
- places it under the checkout's content root with a marker, a partial folder, a lock and a prune (`#compile_sets`, `#place`).

D-4YGMDV6C6WHJW46H sets the rules this rests on:
- compiled JSON is never committed;
- an overlay states only what it changes;
- a test pack exists for tests of mechanisms;
- `scripts/content.sh` is the one place content is compiled;
- an integer past 2^53 is "carried as a string or refused", which nothing enforces yet (B-KJRQ33AI66YYJGGH).

All of that has to carry over with only the authoring side changed. Skelly made the same move (its ADR 0011, roobie/skelly#2541, #2544, #2552), which this design follows where it fits, and departs from where it says why.

Two cornerstones bound the design, and it changes neither in substance:
- D-KLDRXVXUNT5YLWRL: sim surfaces are JSON and CEL, and a server sends only data. What reaches the sim stays compiled JSON.
- D-EXHBTKQYWWCHTYMC: C client, Rust server and Rust core. Node runs only in the checkout's build tooling, as it already does for the fixtures, and never in a peer.

Both records' wording named Jsonnet; the owner approved rewording them in place, words only (call 5, answered).

## Approach

### 1. Where TypeScript is evaluated, and how the result reaches mork-content
**A Node evaluator run by mork-content as a child.** Rust keeps its parsing, printing, validation and placing.

- **mork-content's interface.**
  - The binary is `mork-content <out>`, and `scripts/content.sh` passes `"$content_root"`. The sets compiled are always the binary's own checkout's: `content/sets/*.content.ts`, found from the crate's manifest directory, as the tests find `content/` today. A sets folder can no longer be named, so a folder outside the checkout cannot be compiled against its libraries by accident. mork-content is a checkout tool and never ships: a bundle carries compiled sets only.
  - The library has two entry points:
    - `compile_sets(sets: &Sets, out)`, where `Sets` is either the checkout's `content/sets` or, for tests only, a list of `(name, source text)`;
    - `compile(set)`, the same for one set.

    The `folders` parameter (Jsonnet's library path) goes.
- **The evaluator.** `tools/content/evaluate.mjs` runs as `node evaluate.mjs <repository>`. It reads the list of sets from stdin: a path in `content/sets`, or a name and source text for a test's set. It evaluates each set in a `worker_threads` Worker of its own, so each set has a fresh realm, globals and module cache. Node strips TypeScript's types (Node 26, pinned in `mise.toml`), so no transpiler or bundler sits between a source and its value. The main thread strips the types of every module under `content/`, and of each given set, once, and passes the JavaScript to the Workers through their `workerData`; a Worker never loads the stripper. Why: each Worker that did cost about 35 ms of CPU for the stripper's start-up, which on the measuring host's four cores was taken from the suite's long tests. What still holds: the denials and the resolve and import rules run in each Worker as before, and a module that cannot be read or whose types cannot be stripped fails the sets that import it, attributed to each, not the run. A `.ts` module is only ever loaded from that table, classified by the same decoded path the resolve rules judge, so one the table lacks is refused and never left to Node's own loader. The Workers run in parallel.

  The evaluator prints one line per set, in the order given: the set's document, or its error. An error carries Node's stack; for a test's set, the stack names the set as `content/sets/<name>.content.ts (given)`, never the internal URL.
- **The rest is today's.** mork-content reads each line with serde_json. From there it does exactly what it does today: each field of a set is a file, a string is written as it is and anything else as `serde_json::to_string_pretty`; `validate_folder` judges the folder; `place` puts it in. The sets are taken in sorted order, as now, and every set is evaluated up front, but the first set that fails, in its Worker or in validation, ends the run:
- that set loses its folder (`withdraw`);
- the sets sorted after it are not placed and keep whatever folders they had;
- nothing is pruned.

That is today's behaviour, unchanged, so D-4YGMDV6C6WHJW46H's placing rules carry over as written.
- **When the evaluator itself fails.** This covers failures that leave no line for every set: `node` missing from the PATH, Node older than the type stripping and hooks need, a non-zero exit, truncated or unparseable output.
  - The run fails with Node's stderr, places nothing, withdraws nothing and prunes nothing.
  - That leaves every folder as the last good run left it, each validated then. It is today's state after a run that stops at its first failing set, where the later sets keep their folders and nothing is pruned. A failure of the toolchain is not a failure of any set, so no set's folder is blamed for it.
  - The evaluator checks `process.versions.node` against the major version it needs before anything else and says so plainly. A bare `cargo test` outside mise then names its cause.
  - A Worker that exits without a result (a throw, a top-level await that never settles) is that set's error, since the main thread knows which Worker it was. A Worker that runs past a time limit is terminated, and that is its set's error, so an endless loop cannot hang the build. The limit is a named constant in the evaluator, far above any set's time. Whether a heap out-of-memory in a Worker surfaces as that set's error, or takes the process down as a whole failure, the tracer shows; either way the run fails.
  - `tools/content/tests/sets.rs` tests two cases. A set that fails in its Worker loses its folder, exactly as a set failing validation does. A whole failure places, withdraws and prunes nothing. The seam for the second is an internal entry taking the evaluator's command, which the test points at a missing binary, so no test changes `PATH`.
- **Identities.** The core hashes them from the typed values it loads out of the placed files (D-2SMYAVH65PNJUJ37, D-FTP7PMJWZJPWGMXM), so the evaluator can move an identity only by moving a value. The comparison (section 4) shows that no value moves.
- **Key order and printing.** There is still one printer, Rust's.
  - serde_json's `Map` is a `BTreeMap` while `preserve_order` is off, and no crate turns it on: `Cargo.lock`'s serde_json has no `indexmap`. Its keys therefore print in byte order of their UTF-8, which is code point order, the order Jsonnet prints in. A set's output does not depend on the order a module builds its objects in.
  - Two sets of equal values print the same bytes, so the comparison demands byte identity, which is stronger than criterion 2's "values match".
  - Mork differs from skelly here: skelly's `canonical.mjs` prints because Node writes skelly's outputs, while mork's are written by Rust, which already prints them canonically. Mork takes skelly's refusals but not its printer.
- **What the evaluator refuses.** Before a document leaves its Worker, the evaluator walks it and refuses, naming the path, anything JSON cannot hold as written:
  - an undefined field or array hole;
  - a function, symbol or bigint;
  - a non-finite number, or `-0`, whose sign `JSON.stringify` drops, so that no value changes silently on its way out;
  - an object that is not plain data: a class instance, `Map`, `Date`, an `added` marker left outside `change`, or an object given another prototype by a `__proto__` key;
  - a default export that is a function, since no set takes arguments.
- **Numbers.** TypeScript numbers are doubles, as Jsonnet's are.
  - The evaluator refuses an integer-valued number whose magnitude is past `Number.MAX_SAFE_INTEGER` (`Number.isSafeInteger`). That refuses every double at or past 2^53, integral floats such as `1e16` included. No content field holds such a value, and a field that needs a u64 past 2^53 carries it as a string by its type; none does today (the terrain seed is about 1.6e12). The caveat of D-4YGMDV6C6WHJW46H thus becomes an enforced refusal, and B-KJRQ33AI66YYJGGH closes with it.
  - Other doubles reach Rust as Node's shortest round-trip text. serde_json's default float parse is not guaranteed correctly rounded. Where Node's text and rsjsonnet's text for one double differ, they could parse one unit in the last place apart.
  - The byte comparison shows any such case. A difference fails criterion 2 and goes to the lead with the value, both texts and the source line; neither side is assumed right (Risks).
- **Isolation.** A Worker per set gives each set its own realm. A set that mutates a value a library exported, assigns to a global or patches a prototype changes only its own output, as Jsonnet's immutable values guaranteed. The evaluator installs its denials (section 3) in each Worker before importing the set.
  - Skelly shares one module cache across its sources. Mork chooses isolation over a little speed: the probe ran 45 Workers in parallel in about 0.67 s wall on the loaded build host, against about 0.1 s for one shared process. The tracer measures it on mork's real sets.
- **Naming.** A set is `content/sets/<name>.content.ts`, skelly's suffix for a module whose default export is an output document; its name is the file name without the suffix. Every other `.ts` file is a library, the libraries that sit in `content/sets` today included (`common`, `trial`, `players`, `enclosed`). The rule that no set's name ends in `.partial` stays.
- **Test sets.** A test's set, given by name and source, is evaluated as a module of `content/sets`. Its URL is the one it would have there, with a query that keeps it apart from a real set of that name, and the evaluator's load hook serves its source. Its relative imports (`./test.content.ts`, `../lib/overlay.ts`) therefore name the repository's files exactly as a set in the repository would, and no host path is written into a source. The probe proved the mechanism.
- **Text and JSON imports.**
  - The UI scripts, `importstr` today, are imported as text (`import base from '../ui/base.luau'`). The load hook serves each as a module whose default export is the file's text, and `content/lib/text.d.ts` declares `*.luau` for the typecheck.
  - The asset pin is imported as JSON (`with { type: 'json' }`). tsc follows the import to `assets/skelly-release.json` through `resolveJsonModule`, so `include` need not name it.
- **Output on the console.** A content module has no `console` in its types (section 3). By default a Worker's stdout is piped into the parent's, which is the result channel. So every Worker is created with `stdout: true, stderr: true`, and the evaluator forwards both streams to its own stderr. Only the evaluator's result lines reach stdout. `purity.rs` holds a set that logs through an untyped `console`, with its result intact.

### 2. Overlays
`content/lib/overlay.ts` exports `change(base, changes)` and `added(value)`; Jsonnet's `new` is `added`, since `new` is a reserved word.

**Today's four rules**, enforced at run time in `change`, which throws with the path:
1. A change naming a key the base lacks is refused, as it would change nothing.
2. An addition must be marked `added(…)`, and is refused where the key is already there.
3. A change that is a plain object recurses into the base's value at that key, and is refused when that value is not a plain object ("the overlay changes <path>, which is not an object").
4. Any other change (an array, `null`, a scalar) replaces.

**What TypeScript adds:**
- A key is "there" only as an own property (`Object.hasOwn`), so `toString` and the like are never taken for the base's.
- A "plain object" is one whose prototype is `Object.prototype` or `null`, so arrays and `null` never recurse.
- A change whose value is `undefined` is refused.
- An `added` nested inside an added or replacing value is refused by the evaluator's plain-data walk.
- `change` returns a new object and never mutates `base`.
- Checks are eager. Jsonnet's lazy evaluation never reported a bad change under a subtree a later overlay replaced; TypeScript reports it. This is stricter, and no current set relies on the laziness, which the comparison shows.

**Types, best effort.** `change<T>(base: T, changes: Changes<T>)` maps `T` so that an object literal naming a key the base's type has not got fails the typecheck. It gives up where `T` has an index signature, as every record `keyed` returns does. There, and for `added` at a new key, only the run-time check holds. Criterion 3 rests on the run-time tests, not on the types.

**Tests.** `tools/content/tests/overlay.rs` holds a case per rule and per TypeScript addition above:
- a change of what the base has;
- a missing key, refused;
- an `added` at a new key;
- an `added` at a taken key, refused;
- an object over a non-object, refused;
- an array and `null` replacing, never recursing;
- the base left unchanged after a `change`;
- an inherited key, refused;
- `undefined`, refused;
- a stray `added`, refused.

They run through mork-content, so they cover the library and the evaluator together.

As today, whether a set is an overlay is not enforced. The base and test sets assemble packs, and the other sets overlay one of them by convention and review.

### 3. Purity
The evaluator enforces purity for authored content: it keeps a repeatable compile from being broken by a slip, with the typecheck and the review beside it. It is not a sandbox for untrusted code, and no adversarial bypass of it has been sought. Simulation mods and server-delivered content stay data, never executable TypeScript (D-KLDRXVXUNT5YLWRL), so nothing untrusted is ever evaluated here. Player-installed Luau UI mods are code, but they run in the client's Luau host, never in this evaluator.

The rules are skelly ADR 0011's content module rules:
- a module is a pure function of the files it imports;
- its default export is its document;
- it reads no clock, randomness, locale, environment, network or file system;
- at run time it imports only content modules, content libraries, JSON and the UI scripts as text, each by a relative path;
- it uses erasable syntax only;
- one typecheck covers all content.

**The typecheck.** `content/tsconfig.json` sets:
- `strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `noUnusedLocals`, `noUnusedParameters`, `noImplicitReturns`;
- `noEmit`, `module: "nodenext"`, `target: "es2024"`, `lib: ["ES2024"]`, `types: []`;
- `allowImportingTsExtensions`, `resolveJsonModule`, `erasableSyntaxOnly`, `verbatimModuleSyntax`;
- `include: ["**/*.ts"]`.

With no Node or DOM declarations, `process`, `fetch`, `console`, `require` and timers fail the typecheck; the probe showed this. `content/package.json` holds `{"type": "module", "private": true}` and no dependencies, so that tsc and Node both read `.ts` as ES modules.

`mise run check` gains two steps for the content, and a third for the evaluator (below):
- "content typecheck", `tsc -p content`, which took about 55 ms in the probe;
- a standing negative check: `tsc -p tools/content/impure` on a fixture whose tsconfig extends `content/tsconfig.json`, names its own module in `files` (an inherited `include` would resolve against `content/`), and whose module names `process` and `fetch`. The step passes only when tsc fails with those two errors, so a regression of `types` or `lib` fails check rather than going unseen.

**The evaluator.** In each Worker, before the set is imported:
- **Denied, as skelly's `denyOutsideReads`:** the clock (`Date()`, `new Date()` with no arguments, `Date.now`), `Math.random`, `crypto`, `performance`, `Intl`, the locale methods (`toLocaleString` and its kin, `localeCompare`, `toLocale{Lower,Upper}Case`), `process` and `fetch`. `TZ` is set to UTC.
- **Denied beyond skelly:** `WeakRef` and `FinalizationRegistry`, whose results depend on garbage collection, and code built from strings (`eval`, `Function`). The latter is turned off by `--disallow-code-generation-from-strings` on the evaluator's `node` command line, a V8 flag that holds in every Worker; the probe showed a Worker's `eval` refused, and type stripping unaffected.
- **Refused by the resolve hook:**
  - a specifier that is not relative, Node's builtins included;
  - a `.ts` file outside `content/`;
  - JSON outside `content/` and `assets/`;
  - a `.luau` file outside `content/ui/`;
  - anything else.

  This is skelly's `RUNNABLE_ROOTS` with mork's roots.
- **Left to review:** two things carry host paths. `Error().stack` stays typed and readable, since the evaluator's own error reports need stacks. `import.meta.url` and `import.meta.dirname` give a module's own location. A set that writes either into its output would carry host paths (Risks).

`tools/content/tests/purity.rs` gives each denial and refusal a failing set. All of them go in one evaluator run, so one Node start covers the lot (AGENTS.md, Adding a test), and the test asserts each set's error.

The evaluator itself is plain JavaScript, and it is the one file that enforces purity, on every content compile, so it is held to static analysis as the modules it checks are. The owner ruled (call 7, typecheck-all) that all JavaScript in mork is TypeScript or type-checked JavaScript: standing preference, "using types is preferable in all JavaScript (TypeScript)". So `mise run check` gains a third step, "JavaScript typecheck": tsc with `checkJs` and `strict` over the evaluator and the four `tools/fixtures/*.mjs` files, with Node declarations from `@types/node`, pinned beside typescript (section 5). PILLARS' static-analysis paragraph gains JavaScript. The fixtures mostly call skelly's code untyped, so bringing them in means annotating them. The tracer proves `checkJs` under TypeScript 7 and how mise's `@types/node` is found; if it cannot, the call goes back to the owner.

Skelly's import closures and compile cache are not ported. Mork compiles every set on every run (D-4YGMDV6C6WHJW46H) and has no cache to key. Purity still matters, because it is what makes a compile repeatable, and it is what a cache would rest on later.

### 4. The migration: all at once
All 69 sources move on one slice branch, which merges once, so main never holds Jsonnet and TypeScript copies of one library. Skelly migrates in steps for two reasons, neither of which holds here:
- hundreds of sources and many open PRs: mork has 69 small sources and few open branches that touch content;
- a 42-second compile to cut, source by source: mork's whole compile is short.

So there are no registered pairs, no pair test and no `checkCompileOrder`. The tracer (PLAN.md) proves the path on the test set and its six overlays first, on the same branch.

**The comparison (criterion 2).** It runs in two worktrees, one at the port's base (the last Jsonnet commit) and one at its tip. Each compiles every set with its own mork-content into a scratch root, under the unit's scratch folder on the build host (`compare/jsonnet`, `compare/ts`):
- at the base, `cargo run -p mork-content -- content/sets <root>`;
- at the tip, `cargo run -p mork-content -- <root>`.

`scripts/content.sh` cannot target a scratch root, since `env.sh` fixes `content_root`. `diff -r` of the two roots must be empty: the same set names and byte-identical files, markers included. The command and its output go in the task's Evidence. The tracer runs the same comparison for the sets it ports.

**Timing (criterion 6).** "Cold" is mork-content already built, run on an empty output root, so every set is evaluated, validated and placed. The figure is the median of five runs of the binary, at the base and at the tip, with a second figure for the cold build of mork-content alone, since rsjsonnet leaves the dependency graph.
- The runs are taken on the build host, its load noted beside the figures. It is a build-step figure, not a game budget or the suite's time. The measuring host is reached only through `suite-measure`, which times the suite, and the suite's time there already includes the compile. This is the reading of criterion 6's "timed".
- Both figures go into Evidence, measured rather than claimed, whichever way they fall: a Worker per set may cost more than rsjsonnet saved, and validation may dominate.

### 5. The build and CI
- **Build.** `scripts/content.sh` keeps one line, `cargo run --quiet -p mork-content -- "$content_root"`, and mork-content runs Node itself. Every caller (fixtures.sh, the build task, the bundle, the assets task) is unchanged, and content.sh remains the one place content is compiled.
- **npm packages.** `typescript`, and `@types/node` for the JavaScript typecheck (owner call 7, typecheck-all), both used only by check. Each is pinned exactly in `mise.toml` through mise's npm backend, as `"npm:typescript" = "7.0.2"` is; the probe installed typescript in 1.4 s. There is no `package-lock.json` and no `node_modules` in the repository.
- **Fixtures.** `scripts/fixtures.sh --key` hashes the compiled `actors.json` and the Node version. Both are unchanged by a byte-identical port, so the CI fixture cache stays valid by the port alone; typing the four `tools/fixtures/*.mjs` files (call 7) regenerates the CI fixture cache once.
- **Windows CI.** The windows job only cross-builds (`mise run build-windows`) and compiles no content. Its mise step now also installs the npm packages, which takes seconds. A Windows bundle's content is compiled on the Linux host that bundles it. No Windows host compiles content, and the evaluator uses `node:path` and `node:url` anyway. So a green Windows job proves the cross-build only, not a native Windows content compile.
- **Line endings.** The one source whose bytes reach the output verbatim is a `.luau` file under `content/ui/`, which the evaluator imports as text. The evaluator turns its CRLF into LF as it reads it, so a checkout with `core.autocrlf` or a zip made on Windows compiles to the same bytes as a Linux one. This was chosen over a `.gitattributes`, which only governs git checkouts, leaves an editor, an archive or a copy to chance, and has no test; the compile is the one place all content passes through. TypeScript sources need no such care: a template literal's value has its CRLF read as LF by the language itself, and nothing else of them is copied. A test in `purity.rs` compiles a CRLF and an LF copy of one file to equal text.
- **The bundle.** It carries compiled sets as before; neither the evaluator nor TypeScript ships.
- **Out of scope.** `tools/fixtures/reference.mjs` compiles skelly's own Jsonnet inside skelly's pinned checkout to make reference fixtures. That is skelly's content and skelly's evaluator, in skelly's checkout: it is neither mork content nor part of mork's build, so criterion 1 does not reach it.
- **Names to update.** Sets named by their `.jsonnet` file move to `.content.ts`. The places, all on the port's branch:
  - `scripts/env.sh#content_dir`'s comment, the scenario scripts' comments, `test-support/src/content.rs`, the server and capi tests' comments;
  - `tools/harness/src/trial/plan.rs`'s rung test, which strips `.jsonnet` from set names;
  - `tools/content/src/lib.rs`'s and `main.rs`'s doc comments;
  - the Jsonnet embedded in tools/content's tests (`identity.rs`, `rules.rs`, `dolls.rs`, `actors.rs`, `new_block.rs`, `support/mod.rs`), rewritten as TypeScript;
  - `mise.toml`'s comment on `node` and `mise-tasks/prerequisites.tsv`, which say Node is there for the fixtures only;
  - `PILLARS.md`'s content paragraph and its static-analysis paragraph, which gains TypeScript (`content/tsconfig.json`) and, by owner call 7, JavaScript (the evaluator and `tools/fixtures/*.mjs`), stating that all JavaScript is TypeScript or type-checked;
  - `README.md`.

  The durable records whose refs or text name a `.libsonnet` or `.jsonnet` file are edited on main by the lead, at the merge (AGENTS.md, where unit records are edited).

### 6. The playtest content set of slice/devtools
The set is `content/sets/playtest.content.ts`, an overlay of `base.content.ts` that turns the client's panel off and sets the server's grant to `nobody` (the devtools design). It is written after the port (the owner, 2026-12-11).

### 7. The decision at the slice's end
A new structural decision supersedes D-4YGMDV6C6WHJW46H: "Content is compiled from TypeScript at build time by a Node evaluator mork-content runs, and both peers read only compiled JSON".

What carries over unchanged:
- generated JSON is never committed;
- the overlay rule and its reasons;
- the test pack for tests of mechanisms;
- `scripts/content.sh` as the one place, and who runs it;
- every run compiles every set;
- the placing rules (marker, `.partial`, lock, withdraw, prune);
- validation through the core's loads;
- no evaluator in a peer.

What changes:
- the evaluator: Node, a Worker per set, run by mork-content;
- an integer past 2^53 is refused, no longer "carried or refused";
- a set is `*.content.ts`;
- mork-content compiles only its own checkout's sets;
- a failure of the evaluator as a whole places and removes nothing, while a set's own failure is handled as today (section 1).

A second, local record holds the content module rules: purity, isolation, the import roots, the denials and refusals, cued at `tools/content/evaluate.mjs` and `content/tsconfig.json`. D-WCWESEXMPEBP7WGG stands as the direction.

## Alternatives considered
- **The evaluator writes canonical JSON files, and mork-content validates and places them (skelly's shape).** This needs a second printer (`canonical.mjs`) beside serde_json's, an intermediate folder that can go stale between the two steps, and a content.sh with two commands. It gains nothing, because Rust already prints canonically. Rejected.
- **A JavaScript engine embedded in Rust** (rquickjs or boa, with oxc or swc to strip types). It would keep one binary and no child process. But it is a second runtime and transpiler to pin and vet, it can disagree with Node, which the typecheck and skelly target, and it adds large dependencies. That is the "evaluator of its own to pin" that D-WCWESEXMPEBP7WGG's reasons count against Jsonnet. Rejected.
- **Node does everything, and Rust only validates** (`mork-content validate <folder>`). This moves the tested placing code (lock, partial, prune, withdraw) into JavaScript for no gain. Rejected.
- **In steps, with registered library pairs (skelly's migration).** Its reasons do not hold at mork's size, as section 4 says. It would add a pair test and a compile order, and main would carry two copies of `local/*` while the steps ran. Rejected.
- **One shared process and module cache (skelly).** This is the fastest, at about 0.1 s for a run. But one set's mutation of a library value, a global or a prototype would reach the sets evaluated after it, an order dependence Jsonnet never had.
  - A query per set on every module URL gives each set its own module instances but leaves globals shared.
  - `--frozen-intrinsics` would close the prototypes, but it freezes them before the evaluator can install its denials, and it is experimental.
  - Rejected for a Worker per set. The query mechanism is kept only for test sets' virtual location.
- **One Node process per set.** This isolates as well as a Worker, at about 45 Node starts a run. Rejected for Workers, which isolate the same things for less.
- **A lint profile (Biome with a Grit rule, as skelly does).** It needs npm packages beyond typescript. The typecheck's `lib` and `types` already leave the outside world's names undeclared, and the evaluator denies what the ES library leaves typed. Rejected (owner call 6).
- **Hand-written TypeScript types for the content schema.** These would drift from the core's Rust types. PILLARS.md, "Typed moddability", keeps types in one place per language and generates the other language's from Rust, as the C header is generated. Generating TypeScript types from the core is deferred (owner call 3).
- **Tests writing their sets inside `content/`, or importing the repository by a computed relative path.** The first writes into the source tree during parallel tests. The second puts a host path into source, which the Jsonnet library path existed to avoid. Rejected for the virtual location of section 1.
- **Tests stating changes as JSON with a marker for additions.** That would not exercise the TypeScript overlay. Rejected.

## Risks & open questions
- **Float text.** Node's and rsjsonnet's text for one double could parse one unit in the last place apart under serde_json's default parse. The comparison catches it. The remedy, serde_json's `float_roundtrip` for every reader, the peers included, would be a decision of its own, and the lead takes it to the owner if it arises.
- **`Error().stack` and `import.meta`.** A set that writes a stack or its own location into its output carries host paths, and with them an output that differs by checkout. Review is the only guard; the comparison across two worktrees at different paths would show it.
- **The cost of Workers.** A Worker per set may make the compile slower than rsjsonnet. The tracer measures it on the real sets. If it costs too much, the fallback is one shared process with a query per set, which gives up isolating globals and says so in the module rules.
- **Open branches editing Jsonnet.** task/devtools-tracer edits `local/server.libsonnet`, `packs/mork.body.libsonnet` and `packs/mork.test.libsonnet`, and task/beam adds `sets/beam.jsonnet`. The edits are small (owner call 2).
- **Records with Jsonnet refs.** About 14 decisions and learnings cite `.libsonnet` or `.jsonnet` paths. `dp check` on the slice branch flags them until the lead edits them on main at the merge. The port's report lists each one with its new path.
- **TypeScript 7 is the native compiler.** If it rejects an option section 3 names, the pin falls back to the last 6.x release, and the tracer records why.
- **Test time.** Each tools/content test that compiles through `support::overlaid` starts Node, about 0.1 s. `purity.rs` starts it once. The tracer reports the crate's test time against the suite's budget.

### Owner calls (each with a recommendation; the owner answered all seven on 2026-12-12, drive-calls/2026-12-11-ts-content)
Answers: 1 all-at-once, 2 start-now, 3 backlog, 4 none-now, 5 reword, 6 as-designed, 7 typecheck-all. Only call 7 departs from its recommendation; the text below is the question as asked.

1. **Migration shape.** Recommended: all at once, on one branch, after a tracer on the test set and its six overlays on the same branch. The tracer is reviewed and run in CI but not merged alone, so main never holds two copies of a library. This departs from AGENTS.md's "a tracer merges" for that reason. Steps with registered pairs, as skelly does, are the alternative.
2. **When the port starts relative to the branches editing Jsonnet** (task/beam; devtools' client half and noclip, not yet built). Recommended: start now. The port carries whatever content edits reach main before it merges, and a branch still open after that translates its own edits, which are small. The alternative waits until every open branch editing Jsonnet has merged.
3. **TypeScript types for content generated from the core's Rust types.** Recommended: out of this slice, as a backlog item. The slice keeps the output byte-identical and adds no schema mirror.
4. **A formatter for TypeScript content.** Recommended: none now, since it would be an npm package beyond typescript. Style is held by review, and a backlog item follows if drift shows. B-TGJ3WLXDKC3CF33B's "one Jsonnet style" becomes one TypeScript style, which the port writes.
5. **The cornerstones' wording.** D-KLDRXVXUNT5YLWRL's Decision says "Jsonnet compiled to JSON for data" and its Context "typed Jsonnet envelopes", and D-EXHBTKQYWWCHTYMC's reasons cite "native jrsonnet". Recommended: the owner restates both in words only, landing with the port: "data compiled to JSON", and the jrsonnet reason marked historical or dropped. Left as written, they would contradict the code (PILLARS, Zero drift), and the overarching review would flag them at every pass. D-KLDRXVXUNT5YLWRL itself superseded D-7RVPLTDD2HBAZ6VM only to restate Janet as Luau, which is the precedent. The worker does not touch a cornerstone.
6. **How far mork departs from skelly's tooling.** D-WCWESEXMPEBP7WGG's third reason is one way across the owner's projects. Recommended:
   - purity held by the typecheck and the evaluator, with no Biome profile or Grit rule;
   - isolation by a Worker per set, not one shared module cache;
   - Rust's printer, not `canonical.mjs`;
   - no import closures or compile cache.

   The reasons are in sections 1 and 3: each of skelly's pieces answers a need of skelly's (its npm toolchain, its 750 sources and cache, its Node-written outputs) that mork has not got. The content module rules themselves stay skelly's.
7. **Whether the evaluator is held to static analysis** (overarching review 39, finding 4). Answered typecheck-all: the evaluator and `tools/fixtures`' four `.mjs` files are typechecked in this slice, and the owner's standing preference is that all JavaScript in mork is TypeScript, or type-checked JavaScript ("yes, using types is preferrable in all javascript (typescript)"). As asked, recommended: typecheck the evaluator in check (`checkJs`, `strict`, its own tsconfig), `@types/node` pinned beside typescript; PILLARS' static analysis gains JavaScript and names `tools/fixtures/*.mjs` as not yet under it, with a backlog item (section 3). The alternatives: the same with the four fixture files brought in by this slice, which means annotating files that mostly call skelly's code untyped and regenerating the CI fixture cache once; or the evaluator left untyped, with PILLARS stating the exemption and its reason.

Settled here rather than put to the owner, since they apply existing records: TypeScript is pinned at 7.0.2, and an integer past 2^53 is refused, which applies D-4YGMDV6C6WHJW46H's "carried as a string or refused".
