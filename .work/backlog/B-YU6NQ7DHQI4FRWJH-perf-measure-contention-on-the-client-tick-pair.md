---
created: 2026-12-12
---

# B-YU6NQ7DHQI4FRWJH perf: measure contention on the client tick pair

## Why
The client now reads the tick count and highest tick together to avoid a torn observation. Allocation checks cannot show whether a network update makes a view refresh wait.

## Notes
- task/flake-hunt: contention on core/src/shared.rs#ticks between received Tick datagrams and view refreshes is unmeasured. Distinguish wait from CPU cost if investigating pump latency; preserve the coherent pair.
