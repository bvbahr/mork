---
date: 2026-12-08
read_if:
  - you start a client or server from a script, a test or by hand in a checkout
  - a run fails with no client.json or no server.json
refs:
  - server/src/main.rs#DEFAULT_CONTENT
  - client/src/launch.c#DEFAULT_CONTENT_DIR
  - scripts/env.sh#content_dir
---

# L-5VA4VG3NYQBTN3RW A client or server in a checkout needs --content: content/ holds TypeScript, not compiled JSON

## Observation
Both binaries default to a folder named content beside where they run. In a bundle that is the compiled base set (bundle.sh copies it there); in a checkout it is the TypeScript sources, which hold no client.json or server.json, so a client or server started there without --content fails at load. Main's exposed-key and APPDATA scenarios broke on it after the merge of slice/content.

## Why it matters
Every script and test passes a compiled set, from content_dir in scripts/env.sh or mork_test_support's compiled; a new run that leans on the default works shipped and fails in the checkout.
