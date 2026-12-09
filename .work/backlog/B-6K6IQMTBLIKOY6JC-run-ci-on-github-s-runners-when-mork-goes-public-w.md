---
created: 2026-12-04
---

# B-6K6IQMTBLIKOY6JC Keep the game's content private once it is made, and CI runs without it

## Why
The game's content and mods stay private (owner, 2026-12-08). What content/ holds today is engine and test content, nothing to protect: the content to protect is the game itself, not yet begun. Before game content is authored, it needs a private home, while the repo stays public on GitHub and CI keeps running there without it.

## Notes
The workflow is already GitHub Actions syntax. What CI runs without the private content has to be decided: a small public test content set, or steps that skip what needs the private content and say so. CI moved to GitHub on 2026-12-04 (D-SC4FSQVV67QKFLLA). Where the private content lives (a private repo fetched by pinned digest, as the asset packs are?), how a developer and the build host get it, what CI runs instead (a small public test set, or steps that say they skip), and whether the published history matters (rewriting it or the repo's visibility is the owner's outward call) are the design.
