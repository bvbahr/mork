---
created: 2026-12-23
---

# B-QI6OYWQUE6IM4L6B A caller at the operator's desk waits for ever once the sim has stopped

## Why
`Desk::call` waits for the sim's reply with no end (server/src/desk.rs), and nothing wakes it when the sim's thread
returns. A thread that asks an edit, a spawn or a read while another stops the server, by its session limit, a failed
save or Ctrl-C, then never comes back. Found by the review of task/tiers-gates (2026-12-23); main has it for every
request, and `Server::ask_edit` there only adds a caller. A panic aborts the process, so it strands nobody.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- The way out: the sim closes the desk as it ends and wakes the waiters, who get an outcome that says it stopped.
- Read whether any caller outside the tests can still be at the desk when the server stops, before building it.
