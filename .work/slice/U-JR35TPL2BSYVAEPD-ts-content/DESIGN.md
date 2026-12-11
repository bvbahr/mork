# Design

## Problem
The owner directed that mork's content moves off Jsonnet (D-WCWESEXMPEBP7WGG). Content is to be designed and built in TypeScript, and the game, server and client alike, still reads only JSON. Today 67 Jsonnet sources (about 1,100 lines) under `content/` (sets, packs, lib, local, shared, `packs.libsonnet`) are compiled by the Rust tool `mork-content`. It does three things:
- evaluates each set with rsjsonnet (`tools/content/src/lib.rs#compile`);
- validates the result through the core's own loads (`#validate`);
- places it under the checkout's content root with a marker, a partial folder, a lock and a prune (`#compile_sets`, `#place`).

D-4YGMDV6C6WHJW46H sets the rules this rests on:
- compiled JSON is never committed;
- an overlay states only what it changes;
- a test pack exists for tests of mechanisms;
- `scripts/content.sh` is the one place content is compiled;
- an integer past 2^53 is "carried as a string or refused", which nothing enforces yet (B-KJRQ33AI66YYJGGH).

All of that has to carry over with only the authoring side changed. Skelly made the same move (its ADR 0011, roobie/skelly#2541, #2544, #2552), which this design follows where it fits.

Two cornerstones bound the design, and it changes neither:
- D-KLDRXVXUNT5YLWRL: sim surfaces are JSON and CEL, and a server sends only data. What reaches the sim stays compiled JSON.
- D-EXHBTKQYWWCHTYMC: C client, Rust server and Rust core. Node runs only in the checkout's build tooling, as it already does for the fixtures, and never in a peer.

## Approach

### 1. Where TypeScript is evaluated, and how the result reaches mork-content
**A Node evaluator run by mork-content as a child.** Rust keeps its parsing, printing, validation and placing.
- **The evaluator.** `tools/content/evaluate.mjs` runs as `node evaluate.mjs <repository> <set file>...`. It evaluates every set given in one Node process, which runs TypeScript by stripping its types (Node 26, pinned in `mise.toml`), so no transpiler or bundler sits between a source and its value. It prints one JSON array to stdout, holding either each set's document or its error, with Node's stack.
- **mork-content's side.** `compile_sets` lists `content/sets/*.content.ts` and runs the evaluator once for all of them, with `node` from the PATH, which mise sets. It then reads the array with serde_json. From there it does exactly what it does today: each field of a set is a file, a string is written as it is and anything else as `serde_json::to_string_pretty`; `validate_folder` judges the folder; `place` puts it in, and `withdraw` and `prune` remove what they remove today. A set that fails, in the evaluator or in validation, fails the run in sorted order as now and loses its folder. `compile` (one set) runs the evaluator for that set alone.
- **Finding the evaluator.** The evaluator and the repository root are found from the crate's manifest directory, as the tests find `content/` today. mork-content is a checkout tool and never ships: a bundle carries compiled sets only.
- **Identities.** The core hashes them from the typed values it loads out of the placed files (D-2SMYAVH65PNJUJ37, D-FTP7PMJWZJPWGMXM), so the evaluator can move an identity only by moving a value. The comparison (section 4) shows that no value moves.
- **Key order and printing.** There is still one printer, Rust's. serde_json's `Map` is a `BTreeMap` while no crate enables `preserve_order`, which none does. Its keys therefore print in byte order of their UTF-8, which is code point order, the order Jsonnet prints in. A set's output does not depend on the order a module builds its objects in. Two sets of equal values print the same bytes, so the comparison can demand byte identity, which is stronger than criterion 2's "values match".
  - Mork differs from skelly here: skelly's `canonical.mjs` prints because Node writes skelly's outputs, while mork's are written by Rust, which already prints them canonically. Mork takes skelly's refusals but not its printer.
- **What the evaluator refuses.** Before printing, the evaluator walks each document and refuses, naming the path, anything JSON cannot hold as written:
  - an undefined field or array hole;
  - a function, symbol or bigint;
  - a non-finite number;
  - an object that is not plain data, such as a class instance, `Map` or `Date`;
  - a default export that is a function, since no set takes arguments.
- **Numbers.** TypeScript numbers are doubles, as Jsonnet's are. The evaluator refuses an integer-valued number past `Number.MAX_SAFE_INTEGER` (`Number.isSafeInteger`), so the caveat of D-4YGMDV6C6WHJW46H becomes an enforced refusal and B-KJRQ33AI66YYJGGH closes with it. A source cannot even write such an integer exactly, since its literal rounds at parse. A field that needs a u64 past 2^53 carries it as a string by its type; none does today (the terrain seed is about 1.6e12).
  - Other doubles reach Rust as Node's shortest round-trip text. serde_json reads that text the same way it reads rsjsonnet's text today, so the path a value takes from text into Rust is unchanged.
- **One module graph per set.** The evaluator gives each set its own module instances: its resolve hook carries a `?set=<n>` query onto every file URL in that set's import graph. A set that mutates a value a shared library exported therefore cannot change another set's output. Jsonnet's immutable values guaranteed this, and a TypeScript object does not.
  - Skelly shares one module cache across its sources. Mork's sets are few and small: the probe evaluated a set in 1 to 5 ms and a whole run in under 0.1 s.
  - Globals are still shared within the process. The evaluator freezes the intrinsic prototypes and `globalThis`'s own properties after its own setup, if Node tolerates that, which the tracer tries. If Node does not, that one gap is left to review (Risks).
- **Sets written outside the repository (tests).** Such a set is evaluated as a module of `content/sets`. Its file URL is the one it would have there, with a query that keeps it apart from a real set of the same name, and the evaluator's load hook serves its source. Its relative imports (`./test.content.ts`, `../lib/overlay.ts`) therefore name the repository's files exactly as a set in the repository would, and no host path is written into a source. This replaces Jsonnet's library path, and the `folders` parameter of `compile` and `compile_sets` goes. The probe proved the mechanism.
- **Naming.** A set is `content/sets/<name>.content.ts`, skelly's suffix for a module whose default export is an output document; its name is the file name without the suffix. Every other `.ts` file is a library, the libraries that sit in `content/sets` today included (`common`, `trial`, `players`, `enclosed`). The rule that no set's name ends in `.partial` stays.
- **Text and JSON imports.**
  - The UI scripts, `importstr` today, are imported as text (`import base from '../ui/base.luau'`). The load hook serves each as a module whose default export is the file's text, and `content/lib/text.d.ts` declares `*.luau` for the typecheck.
  - The asset pin is imported as JSON (`with { type: 'json' }`).
- **Output on the console.** A content module has no `console` in its types (section 3). If one logs anyway, the evaluator sends it to stderr, so nothing but the result reaches stdout.

### 2. Overlays
`content/lib/overlay.ts` exports `change(base, changes)` and `added(value)`; Jsonnet's `new` is `added`, since `new` is a reserved word. The rules are today's, enforced at run time in `change`, which throws with the path:
- a change naming a key the base lacks is refused, as it would change nothing;
- an addition must be marked `added(…)`, and is refused where the key is already there;
- an object recurses, while anything else (an array, `null`, a scalar) replaces.

`change` returns a new object and never mutates `base`. `added` returns an instance of a private class. One left outside a `change`, written straight into a document, therefore fails the evaluator's plain-data check rather than leaking a marker into JSON.

The types catch the same mistakes earlier where they can. `change<T>(base: T, changes: Changes<T>)` maps `T` so that an object literal naming a key the base's type lacks fails the typecheck. The run-time check remains the authority, because inferred types widen: `keyed` returns a record, and the typecheck cannot see the record's keys.

The tests are `tools/content/tests/overlay.rs`'s three cases, ported, plus a stray `added` refused. They run through mork-content, so they cover the library and the evaluator together.

As today, whether a set is an overlay is not enforced. The base and test sets assemble packs, and the other sets overlay one of them by convention and review. Nothing new is lost.

### 3. Purity
The rules are skelly ADR 0011's content module rules:
- a module is a pure function of the files it imports;
- its default export is its document;
- it reads no clock, randomness, locale, environment, network or file system;
- at run time it imports only content modules, content libraries, JSON and the UI scripts as text, each by a relative path;
- it uses erasable syntax only;
- one typecheck covers all content.

Two things enforce them, with no lint tool.
- **The typecheck.** `content/tsconfig.json` uses skelly's strict options, `erasableSyntaxOnly` and `verbatimModuleSyntax`, with `lib: ["ES2024"]` and `types: []`. Neither Node's nor the DOM's names exist in content, so `process`, `fetch`, `console`, `require` and timers fail the typecheck; the probe showed this.
  - That is why mork needs no lint profile, where skelly uses Biome's profile and `content-purity.grit`. The ES library leaves only `Date`, `Math.random` and `Intl` typed, and the evaluator denies those.
  - `content/package.json` holds `{"type": "module", "private": true}` and no dependencies, so that tsc and Node both read `.ts` as ES modules.
  - `mise run check` gains a step "content typecheck", `tsc -p content`. The probe took about 55 ms, well inside `CHECK_BUDGET_SECONDS`.
- **The evaluator.** Its `denyOutsideReads` is skelly's: the clock, randomness, the locale, `crypto`, `performance`, `process` and `fetch` throw, and `TZ` is UTC. Its resolve hook refuses:
  - a specifier that is not relative, Node's builtins included;
  - a `.ts` file outside `content/`;
  - JSON outside `content/` and `assets/`;
  - a `.luau` file outside `content/ui/`;
  - anything else.

  This is skelly's `RUNNABLE_ROOTS`, with mork's roots.
- **Tests.** `tools/content/tests/purity.rs` holds a failing set for each refusal.

Skelly's import closures and compile cache are not ported. Mork compiles every set on every run (D-4YGMDV6C6WHJW46H) and has no cache to key. Purity still matters, because it is what makes a compile repeatable, and it is what a cache would rest on later.

### 4. The migration: all at once
All 67 sources move in one change on the slice branch, so main never holds Jsonnet and TypeScript copies of one library. Skelly migrates in steps for two reasons, neither of which holds here:
- hundreds of sources and many open PRs: mork has 67 small sources and two open branches that touch content;
- a 42-second compile to cut, source by source: mork's whole compile is short.

So there are no registered pairs, no pair test and no `checkCompileOrder`. The tracer (PLAN.md) proves the path on the test set first, on the same branch.
- **Comparison (criterion 2).** At the last Jsonnet commit (the port's base), `scripts/content.sh` compiles every set into scratch content root A, using that commit's mork-content. At the port's tip, every set is compiled into B. `diff -r A B` must be empty: the same set names and byte-identical files, markers included. Because Rust prints both, byte identity is the bar, not value equality. The command and its result go in the task's Evidence. The tracer runs the same comparison for the test set alone.
- **Timing.**
  - "Cold" is `scripts/content.sh` run with the content root removed and mork-content already built, so every set is evaluated, validated and placed. The median of five runs is taken on the measuring host, at the port's base and at its tip.
  - A second figure is the cold build of mork-content alone, since rsjsonnet leaves the dependency graph.
  - Both figures go into Evidence, measured rather than claimed, whichever way they fall: validation, not evaluation, may dominate today.

### 5. The build and CI
- **Build.** `scripts/content.sh` keeps its one line: mork-content runs Node itself. Every caller (fixtures.sh, the build task, the bundle, the assets task) is unchanged, and content.sh remains the one place content is compiled.
- **npm packages.** The only package is `typescript`, used only by the typecheck. It is pinned exactly in `mise.toml` as `"npm:typescript" = "7.0.2"`, mise's npm backend; the probe installed it in 1.4 s. There is no `package-lock.json` and no `node_modules` in the repository.
- **Fixtures.** `scripts/fixtures.sh --key` hashes the compiled `actors.json` and the Node version. Both are unchanged by a byte-identical port, so the CI fixture cache stays valid.
- **Windows CI.** The windows job only cross-builds (`mise run build-windows`) and compiles no content. Its mise step now also installs typescript, which takes seconds. A Windows bundle's content is compiled on the Linux host that bundles it. No Windows host compiles content, and the evaluator uses `node:path` and `node:url` anyway.
- **The bundle.** It carries compiled sets as before; neither the evaluator nor TypeScript ships.
- **Out of scope.** `tools/fixtures/reference.mjs` compiles skelly's own Jsonnet inside skelly's pinned checkout to make reference fixtures. That is skelly's content and skelly's evaluator, run in skelly's checkout: it is neither mork content nor part of mork's build, so criterion 1 does not reach it.
- **Names to update.** Sets named by their `.jsonnet` file move to `.content.ts`:
  - `scripts/env.sh#content_dir`'s comment, the scenario scripts' comments, `test-support/src/content.rs`, the server and capi tests' comments;
  - `tools/harness/src/trial/plan.rs`'s rung test, which strips `.jsonnet` from set names;
  - `PILLARS.md`'s content paragraph and `README.md`.

  The durable records whose refs name a `.libsonnet` or `.jsonnet` file are edited on main by the lead, at the port's merge (AGENTS.md, where unit records are edited).

### 6. The playtest content set of slice/devtools
The set is `content/sets/playtest.content.ts`, an overlay of `base.content.ts` that turns the client's panel off and sets the server's grant to `nobody` (the devtools design). It is written by slice/devtools' task/devtools-playtest after this port lands. Until then, devtools edits only the Jsonnet it already has in flight. If devtools reaches its playtest task first, it waits for the port: a Jsonnet playtest set would just be ported again.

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
- the evaluator: Node, run by mork-content;
- an integer past 2^53 is refused, no longer "carried or refused";
- a set is `*.content.ts`.

A second, local record holds the content module rules: purity, a graph per set, the import roots and the refusals, cued at `tools/content/evaluate.mjs` and `content/tsconfig.json`. D-WCWESEXMPEBP7WGG stands as the direction.

## Alternatives considered
- **The evaluator writes canonical JSON files, and mork-content validates and places them (skelly's shape).** This needs a second printer (`canonical.mjs`) beside serde_json's, or files written twice, an intermediate folder that can go stale between the two steps, and a content.sh with two commands. It gains nothing, because Rust already prints canonically. Rejected.
- **A JavaScript engine embedded in Rust** (rquickjs or boa, with oxc or swc to strip types). It would keep one binary and no child process. But it is a second runtime and transpiler to pin and vet, it can disagree with Node, which the typecheck and skelly target, and it adds large dependencies. That is the "evaluator of its own to pin" that D-WCWESEXMPEBP7WGG's reasons count against Jsonnet. Rejected.
- **Node does everything, and Rust only validates** (`mork-content validate <folder>`). This moves the tested placing code (lock, partial, prune, withdraw) into JavaScript for no gain. Rejected.
- **In steps, with registered library pairs (skelly's migration).** Its reasons do not hold at mork's size, as section 4 says. It would add a pair test and a compile order, and main would carry two copies of `local/*` while the steps ran. Rejected.
- **One shared module cache across sets (skelly).** It is slightly faster, but one set's mutation of a library value would reach the sets evaluated after it, an order dependence Jsonnet never had. Rejected for a graph per set.
- **One Node process per set.** This also isolates globals, at about 45 Node starts a run. It is the fallback if the tracer finds that Node will not let the evaluator freeze its intrinsics.
- **A lint profile (Biome with a Grit rule, as skelly does).** It needs npm packages beyond typescript. The typecheck's `lib` and `types` already leave the outside world's names undeclared, and the evaluator denies what the ES library leaves. Rejected.
- **Hand-written TypeScript types for the content schema.** These would drift from the core's Rust types. PILLARS.md, "Typed moddability", keeps types in one place per language and generates the other language's from Rust, as the C header is generated. Generating TypeScript types from the core is deferred, as a backlog candidate.
- **Tests writing their sets inside `content/`, or importing the repository by a computed relative path.** The first writes into the source tree during parallel tests. The second puts a host path into source, which the Jsonnet library path existed to avoid. Rejected for the virtual location of section 1.
- **Tests stating changes as JSON with a marker for additions.** That would not exercise the TypeScript overlay at all. Rejected.

## Risks & open questions
- **Float parsing.** serde_json's default float parse is not guaranteed correctly rounded (its `float_roundtrip` feature is off). Node's text is read the same way rsjsonnet's is today, and the byte comparison proves today's content. If a later value trips over it, the fix is `float_roundtrip` for every reader, the peers included, which is a decision of its own.
- **Globals shared within one process.** A set that assigns to a global or a prototype could change a later set. The tracer tries freezing them; if Node will not allow it, the per-process fallback or review covers it.
- **Open branches editing Jsonnet.** task/devtools-tracer edits `local/server.libsonnet`, `packs/mork.body.libsonnet` and `packs/mork.test.libsonnet`, and task/beam adds `sets/beam.jsonnet`. A branch that merges after the port translates its own edits (owner call 2). The edits are small.
- **Records with Jsonnet refs.** About 14 decisions and learnings cite `.libsonnet` or `.jsonnet` paths. `dp check` on the port's branch flags them until the lead edits them on main at the merge. The port's report lists each one with its new path.
- **TypeScript 7 is the native compiler.** If it rejects an option skelly's tsconfig uses, the pin falls back to the last 5.x or 6.x release, which the tracer settles.
- **Test time.** Each tools/content test that compiles a set starts Node, about 0.1 s. The tracer reports the crate's test time against the suite's budget.
- **The cornerstones' wording.** D-KLDRXVXUNT5YLWRL's decision says "Jsonnet compiled to JSON for data", and D-EXHBTKQYWWCHTYMC's reasons cite "native jrsonnet". This design needs neither changed: what reaches the sim is still compiled JSON, and no evaluator runs in a peer. Whether to restate their wording is the owner's (owner call 5). The worker does not edit a cornerstone.

### Owner calls (each with a recommendation)
1. **Migration shape.** Recommended: all at once, on one branch, after a tracer on the test set on the same branch; the tracer is reviewed and run in CI but not merged alone, so main never holds two copies of a library. Steps with pairs are the alternative.
2. **When the port lands relative to the branches editing Jsonnet** (devtools-tracer, task/beam). Recommended: the port starts once both have merged, or at a point the lead picks; any branch merging after the port translates its own Jsonnet edits.
3. **TypeScript types for content generated from the core's Rust types.** Recommended: out of this slice, as a backlog item. The slice keeps the output byte-identical and adds no schema mirror.
4. **A formatter for TypeScript content.** Recommended: none now, since it would be an npm package beyond typescript. Style is held by review, and a backlog item follows if drift shows. B-TGJ3WLXDKC3CF33B's "one Jsonnet style" becomes one TypeScript style, which the port writes.
5. **Restating D-KLDRXVXUNT5YLWRL's "Jsonnet compiled to JSON for data".** Recommended: restate it as "data compiled to JSON", with no change of substance. Leaving it as written is harmless, since D-WCWESEXMPEBP7WGG already reads it that way.
6. **The TypeScript pin.** Recommended: 7.0.2, the current release and the native compiler.
7. **Integers past 2^53.** Recommended: refuse them, with a string type for a field that needs one. Accepting bigint and printing it exactly is the alternative, but no content needs it, and it would make the evaluator's printing depart from `JSON.stringify`.
