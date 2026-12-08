---
status: accepted
date: 2026-12-04
read_if:
  - you key characters, saves or permissions to a player
  - you touch TLS, certificates or connection trust
refs:
  - core/src/net/trust.rs
  - server/src/characters.rs
---

# D-PGXHPDFUMPM7NPDX Player identity is a client keypair; servers are trusted on first use

## Context
Characters in a save must be keyed by something, and QUIC requires TLS, so self-hosted servers need a certificate story. No accounts or services are in scope.

## Decision
- A client-generated keypair is the player's identity.
- A server keys characters by public key.
- A client trusts a server's certificate on first use and pins it.

## Why
It needs no service and no accounts, and it is familiar from ssh.

## Consequences
- A lost key is a lost character; recovery is out of scope.
- A changed server certificate is shown to the player as a refusal, not accepted silently.
