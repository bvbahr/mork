---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you author, compile or change how content is authored or built
  - you add or change a content set, pack or overlay
  - you take up the move of content off Jsonnet
refs:
  - content
  - tools/content
  - scripts/content.sh
---

# D-WCWESEXMPEBP7WGG Content is to be designed and built in TypeScript; the game reads only JSON

## Context
Content is authored in Jsonnet and compiled to JSON at build time by tools/content's Rust evaluator (D-4YGMDV6C6WHJW46H). The owner's sibling project, skelly, is moving its first-party content off Jsonnet to TypeScript (its ADR 0011 and roobie/skelly#2552), and the owner directs mork the same way (2026-12-11).

## Decision
Mork's content moves to TypeScript modules that a build step compiles to JSON; the game, server and client alike, reads only that JSON, as before. Once slice/ts-content (U-JR35TPL2BSYVAEPD) lands, Jsonnet is removed: its sources, its evaluator and the compile path through it. Until then D-4YGMDV6C6WHJW46H holds and content is written in Jsonnet. How the overlay rules, the validation through the core's types and the compile's place in the build carry over is slice/ts-content's design, which supersedes D-4YGMDV6C6WHJW46H when it lands.

## Why
- The owner's call, made for skelly on its measured grounds: one language and type checker shared with the tools, eager evaluation that fails an invalid value at the compile, no evaluator of its own to pin, and a compile many times faster.
- What the game reads does not change, so peers, mods' compiled JSON (D-KLDRXVXUNT5YLWRL) and identities hashed from typed values are unaffected; only the authoring side moves.
- One way across the owner's projects: content modules, their purity rules and their tooling can follow skelly's instead of a second, diverging practice.

## Consequences
Node, already pinned in mise.toml, becomes part of every content compile. A content module is a pure function of what it imports, as skelly's ADR requires, so a cached output stands for a cold compile. Content from outside the repository stays data: a mod ships compiled JSON, never TypeScript a peer runs.
