---
created: 2026-12-12
---

# B-3OA7FRZQU4YB2RAN The check's two clippy steps run one after the other

## Why
Clippy over the workspace and clippy over the client's library take 12 s and 6 s of the check on CI's linux runner,
in series.

## Notes
- From task/check-headroom (U-DVOIX5QMA7GGPK6P): both take cargo's build lock, so running them side by side gains
  little unless the second reuses the first's artifacts. Not measured.
- Pull rule: start it when the check's budget is at risk again.
