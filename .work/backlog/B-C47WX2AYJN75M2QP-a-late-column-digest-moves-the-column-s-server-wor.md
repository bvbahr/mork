---
created: 2026-12-14
---

# B-C47WX2AYJN75M2QP A late column digest moves the column's server word back behind an edit

## Why
A column's word from the server can go back a version. A held column is at version V with a bad hash. Then a `ColumnEdit` at V+1 arrives, and its hash check fails. Then a late `ColumnDigest` arrives at V, with a hash that differs from the held one. That digest moves `column.server` back from V+1 to V, so the replica forgets V+1 until the next periodic digest.

A healthy single-session server never sends this sequence today. The divergence-recovery path is there for a faulty peer. It came in with 3339f108 (U-CV7LMPAR6GFSZAYX).

## Done-when
`on_column_digest` repairs a same-version mismatch only when the digest is not behind the known server version, as `on_digest` already does (predict-build). A test beside `the_same_version_with_another_hash_is_the_servers_word_against_ours` pins it.

## Notes
- core/src/replica.rs#Replica::on_column_digest
