---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you change how content is authored, compiled, loaded or shipped
  - you write a test or a measured run that needs other content than the base set
  - you put a large integer in content
refs:
  - tools/support/src/placing.rs
  - tools/content/src/lib.rs#place
  - content/lib/overlay.libsonnet
  - content/sets
  - tools/content
  - scripts/content.sh
  - mise-tasks/build
  - scripts/fixtures.sh
  - tools/content/src/lib.rs#compile_sets
supersedes:
  - D-VAPE6NASTUK2KL6Y
---

# D-4YGMDV6C6WHJW46H Content is compiled from Jsonnet at build time, and both peers read only compiled JSON

## Context
Content was hand-written JSON, with test content as whole-file copies held from drifting by tests and variants derived by a node script. The plan left where the pipeline runs to the owner at slice 5b's start (review F6); the owner chose on the 2026-12-07 content sheet.

## Decision
A repo tool compiles Jsonnet to JSON at build time and validates it through the core's types. Server and client read only compiled JSON; generated JSON is never committed. Content in the repo that differs from the base set (test content, measured-run variants) is a Jsonnet overlay stating only what it changes, refused if it names a key the set it overlays lacks or adds one that set has. Tests of mechanisms run on a small test pack in the repo; only tests about the base set read it.

## Why
One path makes one artefact, the same a server sends a client (D-KLDRXVXUNT5YLWRL), and no evaluator ships in the client. Identities are hashed from typed values, so they do not depend on the evaluator. Evaluating in the core or on the server would make a second way to produce the same content. A copy drifts silently, while an overlay always means the set it overlays with its one change, and a renamed key fails it at once. The test pack keeps tuning from moving pinned tests and gives public CI content to run on when the base content stays private (B-6K6IQMTBLIKOY6JC).

## Consequences
Jsonnet numbers are doubles, so an integer past 2^53 is carried as a string or refused. A mod's distributable form is compiled JSON stating only its changes, which the core applies. scripts/content.sh is the one place content is compiled, and whatever reads a compiled set in a checkout runs it first: fixtures.sh, with `--key` or without (and with it the suite, which runs that first), the build task (and with it run, frame, shot and bench), the bundle and the assets task. build.sh does not, so that the suite and a deploy, which call it, compile content once. A run of mork-content compiles every set in content/sets, never some, and leaves its output root holding, of its own folders, those sets alone: it removes each folder there carrying its marker whose set it did not compile, and never touches a folder without the marker (tools/content/src/lib.rs#compile_sets), save a set's half-made folder, `<set>.partial`, which is the tool's by name whatever it holds (no set may be named so, and the set's next placing removes it: tools/support/src/placing.rs), as build.sh leaves its variant's folder holding that build's files alone. A set is made beside its folder, validated there and renamed in; a folder already holding exactly its files is validated where it is and kept; a set that fails to compile or validate loses its folder (tools/content/src/lib.rs#place); and a run holds <out>.lock, so two runs in one checkout wait for each other. So a deleted or renamed set neither ships in a bundle nor answers content_dir, and neither does a set that failed.
