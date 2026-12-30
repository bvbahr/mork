---
status: accepted
importance: structural
date: 2026-12-29
read_if:
  - writing to a stream in the client's network task, adding a message a client sends, or changing how an input is queued
refs:
  - core/src/net/outgoing.rs#Outgoing
  - core/src/net/client.rs#serve
  - core/src/shared.rs#QueuedInput
---

# D-XSNF3IJD7X3SXKVV The client's network loop waits for no write: each stream sends its message a piece at a time, and inputs have a ring of their own

## Context
The client's network task wrote each control message whole before it did anything else. The server's credit for that stream is small on purpose, so a join's requests for ground could hold back the player's inputs and the reading of datagrams for as long as the server took to answer.

## Decision
No branch of the task's loop waits for a write, but for leaving. Each stream has one message under way and writes a piece of it when there is credit; inputs have a ring of their own from the API's thread, so they never stand behind a request.

## Why
More credit would only move the point where it runs out, and it is what keeps the server's memory for one client bounded. A task for each stream would need the session's end agreed between them, and the ends (a goodbye, a breach, a lost connection) are told apart in this one loop.

## Consequences
An input can reach the server before a request queued ahead of it; the server judges no input by what the client has asked for. A message is let go only when the connection has ended, so that the loop reports how. A new message on either stream goes through its `Outgoing`: a `write_all` in the loop brings the fault back.
