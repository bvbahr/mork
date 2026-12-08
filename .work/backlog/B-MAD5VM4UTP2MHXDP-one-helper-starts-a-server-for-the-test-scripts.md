---
created: 2026-12-08
---

# B-MAD5VM4UTP2MHXDP One helper starts a server for the test scripts

## Why
Four scripts start a server, three ways: env.sh's server_start (the base set, one session), client-test.sh's start_server (a content folder), window-ui.sh's serve (a set name), and ui-screen.sh inline. One way of doing one thing is a pillar, and the content slice made the split visible: one takes a folder, one a set name, one neither.

## Notes
From the second overarching review of 2026-12-08 (part 3, P7). One helper in scripts/env.sh taking the log, the sessions, the address and a set name, which the others call.
