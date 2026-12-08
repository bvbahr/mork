---
created: 2026-12-07
---

# B-XBJL6M27JT6TW5W2 (perf) The real client reports input-to-applied latency

## Why
Only the scripted client measures it today.

## Notes
perf. The scripted client (server/tests/support/mod.rs, applied_after) times each input from sending it to the server saying it applied it; the windowed client reports frames and pumps but not this. Have the core keep the same figure for the real client, so play and frame runs show what a player feels.
