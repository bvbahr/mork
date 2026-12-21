---
created: 2026-12-21
---

# B-RJRVREGPFBDCRUZN BBR on a link it fills

## Why
The server sends by BBR by default. In diagnostic runs where two clients shared a 300 to 500 kbit/s link, half or more of what it offered was dropped, its longest gaps passed a second, and the second client's share was never established. A host playing with friends over a home uplink is such a link.

## Done-when
- on a limited shared link, each client's bytes and playable state are sampled over the same time, so that sharing is known
- the longest freezes there are bounded or judged acceptable by the owner, by a cap on what is offered or by a limit for each client

## Notes
- `mork-server --link-rate-kbit` limits the server's whole sending path, so a second client shares it; a limit for each client is not modelled.
- Unexplained and small: BBR sent 10 % more bytes than Cubic on the unlimited impaired link.
- Runs and tables: history of task/impaired-own-feel, U-VIYWOGN7IFPCROXO.
