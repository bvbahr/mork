---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - Block ids, worldgen's reference to blocks and where the pipeline runs are decided and recorded (review F6)
  - Base content compiled from Jsonnet at build time holds the block palette with its light, solidity and colour, worldgen's role table and shape numbers, movement and the actor kinds, in namespaced keyed maps numbered by sorted name
  - A new block added in content needs no code change, proven by a test on an overlay
  - Tuning a value keeps the structural identity and changes the full digest, proven by a test; a structural change moves the structural identity
  - Test content and measured-run variants are overlays stating only what they change, and mechanism tests run on a test pack in the repo
  - Content load time and footprint, chunk generation and terrain's GPU time are measured on rob1 against the budgets, before and after
---

# slice/content

## Purpose
Slice 5b of shared-world's PLAN.md: the declarative pipeline and the base content that holds every value the milestone uses.

## Scope
In:
- The Jsonnet-to-JSON compile tool and its place in build, test, bundle and CI (D-4YGMDV6C6WHJW46H).
- One pack loaded and identified by construction, in the content block on both peers (D-VJ4AJBXXRDPTBKNA, B-H7WQF7SAJOMQ55JR, B-GE4IO7DBECSNTNTK).
- The name registry and the palette sized by content (D-KXNRJ3JUHPPXMNEZ); block light, solidity and colour in the block's entry (D-4LRBHAGACUTIZZP6); the spawn-kit block dropped.
- Worldgen's role table and shape numbers in content, the pin taken by block name (D-4E4CXEBLW34HYYGO).
- Actor kinds as a registry with a model field; a player kind apart from the monster kinds.
- Overlays for test content and variants, and the test pack.

Out:
- Items, the spawn kit and the glowstick (slice 10) and perception values (slice 12): each enters content with its reader (owner, 2026-12-07).
- The cache, pack fetch and per-pack digests (5c); third-party packs, stacking and CEL (moddable).
- Opening worldgen beyond a one-to-one lift of today's numbers.

## Context & constraints
- The owner's calls are on /opt/coding/share/mork/drive-calls/2026-12-07-content.ask.json, all answered as recommended after an Opus review of the options.
- Owner on names: a zombie is not base content, so no base:zombie; pack partitioning and names derive from how skelly partitions its mods (~/devel/skelly, ~/devel/skelly-assets), read at the slice's start and proposed before content is written.
- Owner on the glowstick: lying on the ground it is an item that is not held, never a block (for slice 10). The dropped spawn-kit block's emission of 10 is the only record of its intended light level.
- Dig (6c) touches the same files; the split of core/src/content.rs goes first, as a pure move, after dig merges.
- Evaluator: rsjsonnet 0.5.1 builds on the pinned toolchain, go-jsonnet is in mise; jrsonnet has no stable release since 2021.
- Open for 5c, not here: whether the cache is keyed by the structural identity or the digest, and the width of the identities.

## Next
PAUSED by the owner on 2026-12-07 (no new tasks). Branch slice/content, worktree .claude/worktrees/agent-ab06e44e091b9bba3 (git worktree unlock it if its worker is gone), tip a3deb74 when paused; an Opus worker was mid-slice following this unit's plan. Read the branch's log to see how far it got, then continue from this unit's Scope. Names: proposal at /opt/coding/share/mork/content/names-proposal.md, the owner's sheet /opt/coding/share/mork/drive-calls/2026-12-07-content-names.ask.json is open (product mork.deadvox, packs by skelly's topics, player its own kind); the branch goes on with the recommended names, spelled in one file. Fit and task/input-stream are unmerged and touch mesh.rs, terrain.c, placeable and the API version.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-07 initialized
- 2026-12-07 design pass and an Opus review of its calls done; the review corrected facts, moved the unread values to slices 10 and 12, and added the schema-conventions and test-content calls; notes for the slice: pin worldgen by block name, a declared maximum of block kinds, integers past 2^53 as strings, rsjsonnet 0.5.1 or go-jsonnet as the evaluator, the 5c cache key (structural identity or digest) is open
- 2026-12-07 phase initialize → execute
- 2026-12-07 owner answered the content sheet: every call as recommended; decisions D-KXNRJ3JUHPPXMNEZ, D-4E4CXEBLW34HYYGO, D-4YGMDV6C6WHJW46H, D-4LRBHAGACUTIZZP6; no base:zombie, names derive from skelly's mod partitioning
