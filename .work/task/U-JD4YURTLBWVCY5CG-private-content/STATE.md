---
phase: execute
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - A developer checkout and the build host fetch the owner's private content repo at the version a tracked pin names, with the repo's address in host-local configuration only.
  - The public repo's content needed by CI and every public check is public test content, and CI passes without the private repo.
  - A build that needs the private content and cannot reach it says so, instead of failing obscurely.
---

# task/private-content

## Purpose
A game whose content is private has to load, build and be tested on a developer's machine, while everybody else's checkout and CI work without knowing that it exists.

## Scope
In: how a checkout fetches private content at a pinned version, how a private set imports the public packs it builds on and is compiled, checked and served like any other, and what is said when it can't be reached.
Out: the content itself. Shipping a private game to players, which also needs an answer to what a client may keep of it.

## Context & constraints
- Each game has a folder of its own in the private repository (the owner, 2026-12-26), so a checkout can hold several games and build one of them.
- Nothing tracked here, a pin, a test's output and a commit message included, names the private repository, a game in it or a folder of it (D-GL3QX5ZY5AVEO5GA).
- A content module imports only content by relative paths, and one typecheck covers all of it (D-VYQSZ5MVJX4GJ46N). A folder outside `content/` meets both rules head on.
- The pinned asset packs already reach a build folder one way, and a run that must not unpack refuses (D-6APLHSJFZUOZ2F3A). One more way of fetching has to earn its place beside that one.
- Both compiling places of the build host are taken until the horde is done, so this is designed first and built then, or in a place that is lent.

### Origin
Promoted from backlog: B-6K6IQMTBLIKOY6JC Keep the game's content private once it is made, and CI runs without it

### Why
The game's content and mods stay private (owner, 2026-12-08), and where they live is settled (D-GL3QX5ZY5AVEO5GA): the owner's private content repo, fetched at a pinned version, with public test content for CI and the published history left intact. None of that path exists yet, and it must before the first private game content is authored.

### Done-when
- A developer checkout and the build host fetch the owner's private content repo at the version a tracked pin names, with the repo's address in host-local configuration only.
- The public repo's content needed by CI and every public check is public test content, and CI passes without the private repo.
- A build that needs the private content and cannot reach it says so, instead of failing obscurely.

### Notes
The workflow is already GitHub Actions syntax. CI moved to GitHub on 2026-12-04 (D-SC4FSQVV67QKFLLA).
- Ruling (2026-12-15, private-repo, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): private repo with pinned versions for developers and builds; public test content for CI; published history left intact; settled before authoring private game content (D-GL3QX5ZY5AVEO5GA). The owner named the repo; its address is kept in host-local config, not here.


## Next
Build what DESIGN.md says, once a compiling place of the build host is free or lent. The design was reviewed once (verdict: build after changes) and all five findings are worked in. The build itself is reviewed before it merges, the guard above all: what it lets through can't be taken back.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
