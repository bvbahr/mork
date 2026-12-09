---
created: 2026-12-07
---

# B-C3LCB4HC637CIQQK The suite shows the scenario lines of passing tests

## Why
The suite hides passing tests' output, so dig's scenario numbers show only in the reference machine's world log.

## Notes
Not covered by green-ci: .config/nextest.toml sets status-level and final-status-level to slow, which shows slow tests' status, not passing tests' output. nextest's success-output setting, for the scenario tests alone, is the likely shape.
