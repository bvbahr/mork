---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you author game content or mods that are not engine or test content
  - you change how content reaches a developer, a build or CI
  - you consider rewriting published history or the repo's visibility
refs:
  - content/private.pin
  - mise-tasks/private-content
  - tools/content/src/lib.rs#compile_private_sets
  - scripts/private-content-test.sh
---

# D-GL3QX5ZY5AVEO5GA Private game content lives in the owner's private content repo at a pinned version; public test content keeps CI, and published history stays

## Context
The owner chose on 2026-12-08 to keep the game's content and mods private, while mork stays public on GitHub with CI there (D-SC4FSQVV67QKFLLA). What content/ holds today is engine and test content. B-6K6IQMTBLIKOY6JC asked where private content lives and whether the published history changes; the owner answered private-repo (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json, bl-6k6i), naming the private repo.

## Decision
- The game's private content and mods live in the owner's private content repo. Developers and builds fetch it at a pinned version. A developer may name a clone of their own to work in, and is told each time what they are using and how it differs from the pin.
- The public repo keeps public test content, enough for CI and every public check to run without the private content.
- The published history is left intact.
- The private repo's address is host-local configuration, never written in a tracked file.
- This holds before any private game content is authored.

## Why
- A pinned version makes a build reproducible from its commit, as the pinned asset packs already are.
- Public test content keeps CI and outside readers working without access, so privacy never breaks the public build.
- The published history holds only engine and test content, nothing to protect, and rewriting it would cost every clone for no gain.
- Keeping the address out of tracked files keeps the public repo from pointing at the private one.

## Consequences
- Game content may not be authored in the public repo, and nothing tracked may name the private repo.
- Every public test needs content of its own in the public repo, so it can never lean on private content. How a private game is found, typechecked and compiled is tested with games made up for it.
- What came from a developer's own clone can't be made again from a mork commit. Where that matters, the pinned version has to be asked for by name.
- One game is chosen at a time, and stands on the public content alone, never on another game.
- Playing a game compiles it without the typecheck, so a type error may first show when the game is checked.
- No public check reads a real game. Whoever changes the evaluator, the content types or public content that games import can break one unseen, so the one who has access checks the games before the pin or such a change moves on.
