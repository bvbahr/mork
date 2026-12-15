---
created: 2026-12-08
---

# B-2WDRF7ZP3EXZWRI7 Make compiled-content launches consistent and self-explanatory

## Why
A bare client started from a checkout defaults to the source-tree content/ and fails with "content/client.json: No such file or directory" even when compiled content exists under MORK_OUT/content/base. The bundle duplicates the compiled base set at its root content/ solely to satisfy the binaries' default, while also shipping out/content/base. People should not have to know the content compiler's output path, asset path, or bundle-specific layout to start a client or server.

## Notes
- Refactor the bundle layout/defaults so the shipped compiled base set has one canonical location (e.g. content/base); remove the root-level duplicate, and update bundled launch scripts and tests. Preserve the rule that binaries load compiled JSON, not the TypeScript sources (D-AMIDXHPWYNKEHYTE).
- Provide an obvious checkout-run path for starting either binary, including connecting to an existing server, that finds this checkout's compiled content and assets under mise's MORK_OUT, passes the needed flags, and forwards user arguments. Do not silently use stale content: the build task already compiles the content sets before it builds (mise-tasks/build, D-AMIDXHPWYNKEHYTE), and `mise run run` depends on it, so the launch path goes through that, never a second way to compile content.
- Improve direct binary invocation diagnostics when default content is missing or points at the checkout's TypeScript sources: name the attempted path, explain that compiled JSON is required, and give an actionable --content example. Cover both client and server; respect D-AJ7XTDFRVXWW5TVH for player-facing startup failures.
- Verify fresh-checkout launch, explicit-content invocation, and bundle launch all work and missing-content failures explain recovery without relying on a previous test/build run.
- Prompted by L-5VA4VG3NYQBTN3RW; the bundle's size is a separate question (B-QC7NA3U4P2F2E7IH, not pursued).
