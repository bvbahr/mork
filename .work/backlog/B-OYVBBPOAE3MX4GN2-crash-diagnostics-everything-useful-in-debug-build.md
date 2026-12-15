---
created: 2026-12-04
---

# B-OYVBBPOAE3MX4GN2 Crash diagnostics: everything useful in debug builds, a chosen trade-off in release

## Why
The owner kept abort-on-panic (2026-12-04, FFI sheet) and added: "in debug builds, we must design to capture as much and clear diagnostics as possible. In release builds, i don't know what trade offs we should go for". Today the hook writes one crash log line set; a panic on a core worker, a C crash in the client and a server panic each leave less than a developer needs, and nobody has weighed what a player's build should collect or send.

## Notes
Debug: panic message and location, a backtrace per thread with names, the core's state summary (phase, sessions, last ticks, pump counters), the last N log lines from a ring, the build id and content digest, and for C crashes the signal, faulting address and a backtrace from the crash handler. Release options to put to the owner with a recommendation: the same log without symbols, symbolized later from kept debug info keyed by build id; a minidump; opt-in upload versus local only; size and privacy limits. Server and client alike.
- From the foundation: the alternate signal stack is set on the main thread only, so a stack overflow on another thread leaves no crash report.
- identity-followups: the C crash handlers now install before the window and GL context (window_main.c); a driver that installs its own handlers at context creation would override them (none known). Check when crash diagnostics are designed.
- Ruling (2026-12-15, local-only, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): release builds write local diagnostic logs only, for clients and servers; no automatic upload and no memory dumps. For now logs are found and uploaded by hand. Collection limits and privacy are still agreed before release.
