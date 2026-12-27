---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you write or change a content module, the evaluator or the content typecheck
  - a content set must read something outside content/
refs:
  - tools/content/evaluate.mjs
  - content/tsconfig.json
  - mise-tasks/private-content#typecheck_game
  - scripts/private-content-test.sh
---

# D-VYQSZ5MVJX4GJ46N Content modules are pure, evaluated one Worker per set, and import only content by relative paths

## Context
Skelly's ADR 0011 gives rules a content module must keep so that a compile is repeatable. Mork keeps them with its own import roots; they are enforced where the compile and the typecheck can enforce them, and the rest is left to review.

## Decision
A content module is a pure function of the files it imports; a set's default export is its document, while a library exports what its sets use. It reads no clock, randomness, locale, environment, network or file system, and at run time imports only content modules and libraries, JSON from content/ and assets/, and the UI scripts under content/ui/ as text, each by a relative path. It uses erasable syntax only, and one typecheck covers all public content, with no Node or DOM declarations, so the impure names fail it. A private game's modules keep the same rules and are typechecked together with the public content. They import the game's own folder, or a public module as if the game lay in content/, and reach nothing outside the two. The evaluator runs each set in a Worker with a module graph of its own, denies what the rules forbid before the set is imported, and refuses what its resolve hook does not allow, with a standing negative check that the typecheck still fails on an impure fixture.

## Why
Purity is what makes a compile repeatable, and a repeatable compile is what identities, the fixture cache and any later compile cache rest on. A Worker per set keeps one set's state from leaking into the next. The evaluator is a guard against slips in authored content, not a sandbox: simulation mods and server-delivered content stay data, never executable TypeScript (D-KLDRXVXUNT5YLWRL), so nothing untrusted is evaluated. A private module that has a public one's name is refused, since the same import would otherwise mean one thing in the public content and another in a game. As for skelly's rules, the owner kept them without its Biome profile or its import closures and compile cache (ts-content sheet, skelly-departures).

## Consequences
A module that needs the time, a random number or another file is refused, so such a value is an input stated in content, not a computation. The purity check is a slip guard, so two things stay with review: `Error().stack` and `import.meta.url` carry host paths, and a set that wrote either into its output would break the repeatable compile. The compile pays a Worker per set and no compile cache.
