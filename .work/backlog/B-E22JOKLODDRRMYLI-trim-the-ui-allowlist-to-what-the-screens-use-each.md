---
created: 2026-12-04
---

# B-E22JOKLODDRRMYLI Trim the UI allowlist to what the screens use, each opening with its reason

## Why
TODO: the need or problem, and who has it.

## Notes
For the UI host slice, per D-XWZZ4ZLC54CTEBWR: start from the probe's allowlist (spike/ui/src/luau_env.c), cut every built-in no screen uses (patterns first), and write each kept name's reason beside it. Owner: least privilege, opened only for a good reason.
