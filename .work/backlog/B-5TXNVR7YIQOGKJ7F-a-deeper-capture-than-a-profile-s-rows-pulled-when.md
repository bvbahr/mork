---
created: 2026-12-11
---

# B-5TXNVR7YIQOGKJ7F A deeper capture than a profile's rows, pulled when a profile cannot explain a stutter

## Why
A play profile's rows say which frames stuttered and which system, GPU span or job was in them, not which function or in what order inside a frame. When a profile cannot explain a stutter, a deeper capture is the next tool.

## Notes
- The owner chose rows only for slice/perf-hud (U-GEEC7FCEUHFLLWEH, sheet `drive-calls/2026-12-10-perf-hud`, timeline: rows-only), a deeper capture to the backlog, pulled when a profile falls short.
- Options weighed there: a sampling profile from the join script (call stacks, Linux only), span events per thread in a trace viewer's format, Tracy as a build variant (a C++ dependency with its own threads and memory, against D-3HPAQES75JLJC2T7).
