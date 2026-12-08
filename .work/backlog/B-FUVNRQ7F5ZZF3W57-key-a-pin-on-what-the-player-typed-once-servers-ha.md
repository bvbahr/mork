---
created: 2026-12-08
---

# B-FUVNRQ7F5ZZF3W57 Key a pin on what the player typed once servers have hostnames

## Why
A pin is keyed on the socket address today (core/src/net/trust.rs#Pins). When servers can be named by hostname, the pin must key on what the player typed, or a server whose address moves asks again and two servers behind one address share a pin.

## Notes
Single player on an ephemeral loopback port (D-B55FU43Y54ZJ5EEM) must neither ask the player nor collide with a stale pin of another port: its server's key is the player's own to trust.
