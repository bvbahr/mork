---
date: 2026-12-11
read_if:
  - you write a comparison in an awk print or printf
refs:
  - scripts/wall-check.sh
---

# L-PE76LZZDMMLWXNWB An unparenthesised > in awk's printf arguments is an output redirection

## Observation
awk (mawk on the build hosts, and POSIX awk's grammar generally) reads an unparenthesised `>` in a print or printf argument list as an output redirection, so `printf "%d", a > b` writes to a file named after b instead of printing a comparison. A comparison there needs parentheses: `printf "%d", (a > b)`.

## Why it matters
The script runs without an error and leaves a stray file, so the wrong output reads as a logic bug elsewhere.
