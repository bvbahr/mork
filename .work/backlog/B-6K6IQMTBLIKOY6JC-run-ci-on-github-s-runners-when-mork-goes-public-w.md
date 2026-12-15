---
created: 2026-12-04
---

# B-6K6IQMTBLIKOY6JC Keep the game's content private once it is made, and CI runs without it

## Why
The game's content and mods stay private (owner, 2026-12-08), and where they live is settled (D-GL3QX5ZY5AVEO5GA): the owner's private content repo, fetched at a pinned version, with public test content for CI and the published history left intact. None of that path exists yet, and it must before the first private game content is authored.

## Done-when
- A developer checkout and the build host fetch the owner's private content repo at the version a tracked pin names, with the repo's address in host-local configuration only.
- The public repo's content needed by CI and every public check is public test content, and CI passes without the private repo.
- A build that needs the private content and cannot reach it says so, instead of failing obscurely.

## Notes
The workflow is already GitHub Actions syntax. CI moved to GitHub on 2026-12-04 (D-SC4FSQVV67QKFLLA).
- Ruling (2026-12-15, private-repo, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): private repo with pinned versions for developers and builds; public test content for CI; published history left intact; settled before authoring private game content (D-GL3QX5ZY5AVEO5GA). The owner named the repo; its address is kept in host-local config, not here.
