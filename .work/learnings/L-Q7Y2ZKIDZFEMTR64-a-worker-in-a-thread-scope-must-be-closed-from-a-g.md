---
date: 2026-12-13
read_if:
  - you test a worker thread inside std::thread::scope
  - a test hangs instead of failing
refs:
  - server/src/storage/writer/tests.rs#Serving
---

# L-Q7Y2ZKIDZFEMTR64 A worker in a thread scope must be closed from a guard, or a failed assertion hangs the test for ever

## Observation
A writer test hung for 50 minutes. An assertion failed, the panic unwound past the explicit close at the end of the body, and the scope's join then waited on a writer that was never told to stop.

## Why it matters
A scoped worker test must close the worker and release its gates from a drop guard so that a failure fails rather than hangs; a trailing close call only runs on success.
