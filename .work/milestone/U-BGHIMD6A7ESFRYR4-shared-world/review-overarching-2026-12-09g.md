# Overarching review 12 (2026-12-09, main at 29d29bb)

Reviewer: openai-codex/gpt-6.2-astra through pi (brief: the changes since review 11 at edcc285, stamp-identity, block-key-reasons, stalled-names); every finding checked by Fable against the code before it was applied.

## Findings and what became of them

1. Stamp identity: `stamp.sh` honours an inherited GIT_INDEX_FILE where deps.sh unsets git's variables (records against code: two ways of one thing); the `assume-unchanged` half is a git edge nothing sets, a note only. → B-VM2A6U3LG2G2JISN (with 2).
2. `stamp.sh name` exits 0 with nothing when identity fails, and build.sh samples the identity twice. → B-VM2A6U3LG2G2JISN.
3. A bundle compiles content and copies run scripts from the checkout at bundle time, checked against nothing, though bundle.sh, deploy.sh and D-RD4M4XKIL3AKTVZI say it names the code measured. → B-IOGYWWEW6LCSOPLY.
4. D-WOOMKLKSYA4SIZUH and D-WBK5FRXWG7ZVCJJW said a build waits during a stall; the code drops and counts it, deliberately and tested (records wrong). → applied: both records now say a build due during a stall is dropped, counted as stalled and never retried.
5. Content errors lose the key the author edits (actor kind by number, Rust variant for a player-text field). → note on B-JBYTBGQYNZ6XL2LA.
6. "Stalled" still names a peer that stopped reading, and "hold" a taken seat and a pushed-back ask, in tests and comments (code wrong). → note on B-BCBM5NPZW5TPH7GH, with pilot.rs:95 and threads.c's "wall clock"; L-DWIWCXT426VUQH5J's `Stalled` type corrected to `Unread` (applied).
7. Live records still said "held" for a stalled step. → applied: D-4CXQJOFPTWSCCYRH, L-A7M3MVIYH64DNZCV, B-2FX4KSGVN4YCPKWC; B-JJEYQYX6YGNPH5B3 said "a stalled client" for one that fell behind (Fable, applied).
8. D-WBK5FRXWG7ZVCJJW carries no importance though it governs C API results, protocol names, content keys, counters and player text across units. → a call for the owner (the owner's rule: structural proposals go on a Fable-checked sheet).

Also found by Fable: "stall" for a frame that waits (client/src/gpu.h:15, D-WAITJHUJJGGWCIPM, B-XPGFJ6GACLA4TNIO) beside the stalled step. → a call for the owner, with 8.

## Calls for the owner
drive-calls/2026-12-09-overarching-12.ask.json: D-WBK5's rank; "stall" for a frame.
