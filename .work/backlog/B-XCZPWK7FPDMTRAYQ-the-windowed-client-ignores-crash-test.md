---
created: 2026-12-08
---

# B-XCZPWK7FPDMTRAYQ Each client binary refuses the options it does not use

## Why
An option a client binary accepts and ignores reads as working: a run or a test that passes `--crash-test` to the windowed client gets a normal run, so a crash-handling check can pass having tested nothing, and the same holds for every option one binary reads and the other only parses.

## Notes
The shared parser (client/src/launch.c) lets each binary accept the other's options and ignore them. The windowed client takes `--crash-test` (the usage line says "(headless)"), and task/pitch adds `--pitch` "(headless)". The headless client takes --shot, --viewpoint-shots, --ui-*, --break-every and --place-every, which only window_main.c and ui_window.c read. Refuse them in the binary that does not use them, or split the options each binary takes.
