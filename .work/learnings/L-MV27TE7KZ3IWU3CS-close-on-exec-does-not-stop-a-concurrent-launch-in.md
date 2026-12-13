---
date: 2026-12-13
read_if:
  - you take an OS file lock in a process that also launches others
  - reopening a just-closed lock fails intermittently
refs:
  - server/src/storage.rs#WorldLock
---

# L-MV27TE7KZ3IWU3CS Close-on-exec does not stop a concurrent launch inheriting a lock until exec, so a lock file needs an explicit unlock

## Observation
Parallel storage tests that reopened a world right after dropping it failed now and then with the lock still held, though the lock file was opened close-on-exec. A process launched concurrently from another thread inherits the open file description between its fork and its exec, and with it the flock, so the lock outlives the parent's close for that moment. An explicit unlock before closing ended the failures.

## Why it matters
A flock belongs to the open file description, not the descriptor, so closing releases it only when no fork still shares it. Any lock the server or its tests release and retake must unlock explicitly.
