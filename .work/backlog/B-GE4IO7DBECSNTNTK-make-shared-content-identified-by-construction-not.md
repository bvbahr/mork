---
created: 2026-12-04
---

# B-GE4IO7DBECSNTNTK Make shared content identified by construction, not by remembering to feed it

## Why
TODO: the need or problem, and who has it.

## Notes
The handshake's Scope trait keeps local files out of the identities, but a new PeerShared file compiles without Identified, and of_this_build must remember to feed it. In slice 5b, load every shared file through one function that also feeds the identities, and move pack names out of the structural identity once pack contents are hashed.
