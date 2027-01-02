---
status: accepted
importance: structural
date: 2027-01-02
read_if:
  - code in the port's core or sim wants the time, chance, a file or the network
  - you add a package or a service to the port's Blood
refs:
---

# D-SBO2G7UN6RPZXJNL The port's core and sim may reach nothing outside themselves, and a check closes what Blood leaves open

## Context
The sim must give the same answers for the same inputs, and generation the same on every system (D-276Z5EFVMZJ73CIW). In Rust nothing but review keeps a clock or a file out of them. Blood knows for each package what it may reach.

## Decision
The port's shared core and its sim are packages that may reach nothing: no file, clock, chance or network. Whoever needs one of those is another package, and hands the sim plain values.

## Why
The compiler then refuses what a reviewer would have to see. Two holes stay open in Blood 0.0.28: the time can be read for measuring without asking, and a function may ask its caller for a service. So the commit's check searches both packages for these, their tests left out.

## Consequences
What of the Rust's core reaches out today (the content cache, the connection, the clock) is split off as it is ported, and can't keep its module's place.
