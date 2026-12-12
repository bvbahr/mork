---
created: 2026-12-12
---

# B-LBW5FKFYWMGSNLTR Lint the client's sources under the analyzer side by side

## Why
C analysis is the check's largest step after shell analysis went side by side (16 s of the check on CI's linux runner),
so it is where the check's next headroom is.

## Notes
- From task/check-headroom (U-DVOIX5QMA7GGPK6P): `scripts/lint-c.sh` compiles each client source under
  `gcc -fanalyzer` in a serial loop. Side by side, as `scripts/lint-shell.sh` now lints, it would shorten the step by an
  amount not measured; the script also has serial work (the banned-function and header greps, `header.sh`, `deps.sh`).
- Pull rule: start it when the check's budget is at risk again.
