---
date: 2026-12-08
read_if:
  - you wait on a CI run with gh
  - you brief agents that dispatch and watch CI
refs:
  - .github/workflows/ci.yml
---

# L-JND4OT3TJWTZLXM6 Several agents running gh run watch at its default interval spend GitHub's hourly API limit

## Observation
On 2026-12-08 the account's core API limit ran out (0 left, about 13 minutes to its reset) with four agents each watching a CI run through gh run watch, which polls every 3 seconds, besides their own gh calls. A watch refused by the limit exits nonzero, which reads as a failed run.

## Why it matters
A spent limit stops every agent's CI at once and fakes red runs. Watch with gh run watch --interval 120 (runs take minutes, and the owner polls GitHub's API no more often than every 120 s), and read a nonzero watch exit with gh run view before calling a run failed.
