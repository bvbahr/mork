---
status: accepted
date: 2027-01-02
read_if:
  - you port a piece to Blood and have to show that it does as the Rust does
  - you change what the Rust's oracles record, or who reads it
refs:
---

# D-OSRBEOEOZP44TFFD A ported piece is held to recordings of what the Rust answers

## Context
A port has to show that it does as the Rust does, over far more cases than the tests name. Calling both in one process would mean building the C interface anew for every piece, to throw it away at the end.

## Decision
The Rust writes down many questions with its answers, and the Blood is held to that recording. A few are kept in the repository and run with the ordinary tests; thousands are made anew at each merge that touches the piece.

## Why
- One hash over everything says that something differs, and not where. A recording names the first case.
- Most of a world is air or rock, and most steps are on flat ground, so a large number proves little. Each recording counts its kinds of cases, and fails where too few are hard ones.
- The same recordings serve to time both languages over the same work.

## Consequences
- A comparison is only as good as what was asked: made-up chunks without a depth of exactly zero let a fault through. So each group is seen to fail with a fault planted.
- The Rust goes at the end of the port, and with it the thousands. So a test that holds a rule of the game is ported with its piece, and a case that only a recording caught is kept as a small one.
- The layout stands in both languages, and a change to it is made in both at once.
