---
created: 2026-12-17
needs: owner
---

# B-7PLIIU5E2HYBKCCN View distance stated once in content, and logged at join

## Why
The server's and client's view distance must agree and are repeated in three files of `content/local` (server.ts, client.ts, view.ts); the owner's edits broke the build on the vertical one. The trial sets already derive all of it from one number (`content/sets/trial.ts`, `view`). The client log states the view in chunks only, so a profile the owner sends does not say which metres, coarse steps or fog it ran with.

## Done-when
- content/local states the view distance once; server, client, coarse steps and fog derive from it, and the build refuses a client distance beyond the server's
- The client logs the view in metres, its coarse steps and fog at join

## Notes
- The owner works on it from the agent2 session (2026-12-17), after B-BBB26RYES4MQHNOY; plan on the shelf, handoff/2026-12-17-agent2-plan.md
