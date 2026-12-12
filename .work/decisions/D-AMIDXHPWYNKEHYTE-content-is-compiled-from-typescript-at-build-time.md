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
An integer past 2^53 is refused, since the evaluator's numbers are doubles. A mod's distributable form is compiled JSON stating only its changes, which the core applies. A failure of the evaluator as a whole places and removes nothing; a set's own failure is handled set by set.

scripts/content.sh is the one place content is compiled, and whatever reads a compiled set in a checkout runs it first: fixtures.sh, with `--key` or without (and with it the suite, which runs that first), the build task (and with it run, frame and shot), the bundle and the assets task. build.sh does not, so that the suite and a deploy, which call it, compile content once. A run of mork-content compiles every set in its checkout's content/sets, never some, and leaves its output root holding, of its own folders, those sets alone: it removes each folder there carrying its marker whose set it did not compile, and never touches a folder without the marker (tools/content/src/lib.rs#compile_sets), save a set's half-made folder, `<set>.partial`, which is the tool's by name whatever it holds (no set may be named so, and the set's next placing removes it: tools/support/src/placing.rs). A set is made beside its folder, validated there and renamed in; a folder already holding exactly its files is validated where it is and kept; a set that fails to compile or validate loses its folder (tools/content/src/lib.rs#place); and a run holds <out>.lock, so two runs in one checkout wait for each other. So a deleted or renamed set neither ships in a bundle nor answers content_dir, and neither does a set that failed.
