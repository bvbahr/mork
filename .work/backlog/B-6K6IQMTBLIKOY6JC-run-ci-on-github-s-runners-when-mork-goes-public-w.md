---
created: 2026-12-04
---

# B-6K6IQMTBLIKOY6JC Run CI on GitHub's runners when mork goes public, without the private content

## Why
The owner will publish mork as a public GitHub repo, and CI moves to GitHub's hosted runners then (owner, 2026-12-04, answering the foundation sheet and after). Until then a scripted clean-clone run stands in, and nothing guards main between runs. The content and the mods stay private, so the public CI cannot see what the private tests load.

## Notes
The workflow is already GitHub Actions syntax. What CI runs without the private content has to be decided: a small public test content set, or steps that skip what needs the private content and say so. Revisit the mise-action token, which is empty for Gitea today.
