---
created: 2026-12-17
---

# B-EEVE6J5DVPKHK4PA Subagents build into the lead's build folder

## Why
The lead's session carries `CARGO_TARGET_DIR` and `MORK_OUT` for main's checkout, and its worktree subagents inherit them: a bare `cargo` or a script run outside `mise run` in a worktree builds into main's target, and main's `cargo run` of the harness then ran the branch's harness (2026-12-17: integrate refused a review fix with a rule only the branch had, and stopped once on a usage error). A wrong binary under main's integrate or gate passes or refuses on code main does not hold.

## Done-when
- A script run in one checkout with another checkout's `MORK_OUT` or `CARGO_TARGET_DIR` in its environment refuses or uses its own, and says which.
- A worktree subagent's bare `cargo` cannot write into main's target.

## Notes
Until then every coder brief says to run cargo and scripts as `env -u CARGO_TARGET_DIR -u MORK_OUT …` or through `mise run`. scripts/env.sh takes `out=${MORK_OUT:-…}` from the environment; mise.toml derives both from the config root.
