---
created: 2026-12-04
---

# B-XEFXTFTCX2Y63TAX Harden the UI host: the review's low items

## Why
The UI host's final review found only low items, left for when more builds on the host. The trust prompt (11a) has since landed without them, so they are due with the next screen.

## Notes
- **A stop's interrupt can be cleared:** `ui_host_stop` sets it without the lock, and `begin_phase` clears it, so a runaway caught in that window runs until abandoned. Interrupt under the lock, or check quit in `begin_phase`.
- **Reject cases don't check their reason:** `scripts/ui-analyze.sh` takes any analyzer failure as the right reject; match each case's expected error.
- **command_flood.luau:** its comment miscounts the rows without a child list, and its size is tuned to the text budget; assert the command count.
- **--ui-hold:** it counts frames still, not consecutive ones, and is accepted without `--ui-clicks`.
- **Closing has no test:** no C API test of a welcome that arrives while closing.
- **TSan:** no build covers the UI's threads.
- **A stopped script stays stopped** for the run; nothing reloads it or reclaims its memory (D-XWZZ4ZLC54CTEBWR allows this; a mod author will want a reload).
- **Memory limits:** per-category limits (`lua_setmemcat`) were never tried; the pool is the only cap.
- **A shrunk block** keeps its full size in the pool until freed, so Luau's count reads under what the pool holds.
