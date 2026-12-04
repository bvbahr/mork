---
created: 2026-12-04
---

# B-J4DBWMZU4UB7D243 client-test reads a server log before the server has created it

## Why
TODO: the need or problem, and who has it.

## Notes
scripts/client-test.sh reads server-*.log / client-killed.log right after starting the process, printing a harmless "cannot open" line, once seen in the asan variant. Wait for the file before reading it.
