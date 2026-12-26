---
phase: finalize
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
Nothing is left. All three criteria hold.

## Evidence
All on gpc21, which is both a developer's machine and the build host, on the branch's tree with the pin (2026-12-26).

- First criterion: `private-content fetch` brought the pinned commit from the real repository, and `check` typechecked and compiled a set of it, once from the local clone and once from the pin. The address stands in one host-local file.
- Second criterion: CI knows no private repository and is green, on Linux and Windows, for the branch (run 51982922508) and for main (run 51985207497). On the measuring host the suite took 146 of its 158 s, 8 of them the new step. The first counted run there stopped in the new step, on two things the test took from gpc21: a build folder outside the home folder, and mise in a folder of its own. Both were made to fail on gpc21 before they were mended.
- Third criterion: with an address where nothing answers, `fetch` ends with 1 and says "unreachable repository", without the address.
- The guard, by a dry-run push to both addresses: 1.3 s for a branch both have, 4.3 s for a new one, and a listed word in a commit message refused at both. With the real list it read all 83 branches and tags, local and remote, and found nothing. It is installed in the clone's shared hooks: from a linked worktree a clean push passed in 5 s and one with a listed word was refused at both addresses, both as dry runs. The commit that closes this unit is the first real push through it.
- Reviewed by astra: 8 findings, 7 mended. Left as it is: files of a private game outside its content folders are read before their import is refused, which shows nobody anything.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
