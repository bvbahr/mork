---
created: 2026-12-09
---

# B-TFJJWMMNKLCORSTS Harness step 2: the process layer and every script that uses it move into tools/harness

## Why
task/harness-language's step 1 moved the measurement law into tools/harness. Its design's step 2 is the process layer: env.sh's server_start, server_log_address, server_log_fresh, window_client and display_refresh_hz become the harness's supervisor (one type that owns a process group and kills it on drop, on a panic and on a caught signal, and one wait for a log line with a deadline), and every script that uses them moves with them: client-test, window-ui, window-smoke, ui-screen, play, bench, frames with its frame runs, window-play, pitch, doll-close and doll-grounded. The shell's one EXIT trap per shell, four ways to start a server and six wait-for-a-line loops go with it.

## Notes
- Its own unit, after step 1 (merged). Read task/harness-language's DESIGN.md first (`dev-proc dig U-TVC5SXMRLGBEEUFG`): Approach, Migration, and the records to repoint under "Records the lead edits", Step 2.
- Absorbs B-MAD5VM4UTP2MHXDP (one helper starts a server), met by construction, and B-AHDLGENGYCIIONZC (judge a measurement's starting power profile and supply), which becomes one call to the harness's verdict.
- B-QCG4VN2KZZ4TX5TD (a startup failure inside a stamped run judged by the gate) touches the same starts: do it with or before this.
- The scenarios are harness subcommands, not nextest tests.
