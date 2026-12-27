---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you change how content is authored, compiled, loaded or shipped
  - you write a test or a measured run that needs other content than the base set
  - you put a large integer in content
refs:
  - tools/content/evaluate.mjs
  - tools/content/src/lib.rs#compile_sets
  - tools/content/src/lib.rs#place
  - tools/content/src/lib.rs#compile_private_sets
  - tools/support/src/placing.rs
  - content/lib/overlay.ts
  - scripts/content.sh
  - scripts/fixtures.sh
  - mise-tasks/build
  - content/tsconfig.json
supersedes:
  - D-4YGMDV6C6WHJW46H
---

# D-AMIDXHPWYNKEHYTE Content is compiled from TypeScript at build time by a Node evaluator mork-content runs, and both peers read only compiled JSON

## Context
Content was authored in Jsonnet (D-4YGMDV6C6WHJW46H). The owner moved it to TypeScript (D-WCWESEXMPEBP7WGG), following skelly's move (its ADR 0011), on the ts-content sheet of 2026-12-12; this record states what that move changed and what it kept.

## Decision
A repo tool, mork-content, compiles content from TypeScript to JSON at build time by running a Node evaluator, and validates it through the core's types. Server and client read only compiled JSON; no evaluator runs in a peer, and generated JSON is never committed. Content in the repo that differs from the base set (test content, measured-run variants) is an overlay stating only what it changes, refused if it names a key the set it overlays lacks or adds one that set has. Tests of mechanisms run on a small test pack in the repo; only tests about the base set read it. All JavaScript in mork is TypeScript or type-checked JavaScript (the owner, 2026-12-12), so the evaluator and the fixtures' scripts are typechecked beside the content.

## Why
One path makes one artefact, the same a server sends a client (D-KLDRXVXUNT5YLWRL), and no evaluator ships in the client. Identities are hashed from typed values, so they do not depend on the evaluator. Evaluating in the core or on the server would make a second way to produce the same content. A copy drifts silently, while an overlay always means the set it overlays with its one change. The test pack keeps tuning from moving pinned tests and gives public CI content to run on when the base content stays private (B-6K6IQMTBLIKOY6JC). TypeScript gives content types and one typecheck over all of it, and Rust's printer stays the one place JSON is written, so the compiled bytes did not change in the move.

## Consequences
A public set is a `*.content.ts` file in content/sets, and a private game's is one in that game's own sets folder (D-GL3QX5ZY5AVEO5GA). An integer of magnitude 2^53 or more is refused, since the evaluator's numbers are doubles. A mod's distributable form is compiled JSON stating only its changes, which the core applies. A failure of the evaluator as a whole places, withdraws and prunes nothing. A set's own failure fails the run and loses that set's folder, but the sets before it stay placed, the later ones are left untouched and pruning is skipped.

scripts/content.sh is the one place public sets are compiled, so that every reader of one in a checkout (fixtures, the build task, the bundle, the assets task) gets the same artefact, and build.sh does not compile, so that the suite and a deploy, which call it, compile content once. A run compiles every set of its source, never some, so that the output root holds those sets and no stale one: a deleted or renamed set neither ships in a bundle nor answers content_dir, and neither does a set that failed. Only folders this tool wrote are removed, which its marker shows, so a folder of anyone else's is safe; the one exception is a set's `<set>.partial` folder, whose name the tool reserves for its half-made output. Its placing, locking and half-made-folder rules are in tools/content/src/lib.rs#compile_sets, #place and tools/support/src/placing.rs.

A source is the checkout's content/sets or one chosen private game, and each has an output root of its own. One root for both would have either run remove the other's sets as stale, and a bundle, which takes the public root whole, would ship a private set. Everything else is shared: the same tool, evaluator, core types and validation, so a change to any of them is a change to private games too.
