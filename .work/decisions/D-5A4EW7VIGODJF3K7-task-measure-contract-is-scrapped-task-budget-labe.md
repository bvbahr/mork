---
status: accepted
date: 2026-12-10
read_if:
  - you look for where the measurement contract's citations were repointed after the host move
refs:
  - .work/decisions/D-RU5OXNOXJ2EKDEIZ-rob1-stays-the-reference-machine-and-builds-nothin.md
---

# D-5A4EW7VIGODJF3K7 task/measure-contract is scrapped: task/budget-labels repoints the deleted measurement records

## Context
Two leads drove mork at once on 2026-12-10 (the old host's and deb15's), and both found the host move had deleted D-I3IQ65MTM54VNXKW and D-XOGMLIGS5HT6DYH4 while code still cited them. The old host's lead opened task/budget-labels (U-ZY7HUGWUVJJORLKP) and stated the gate in D-RU5OXNOXJ2EKDEIZ; deb15's opened task/measure-contract (U-I33HESW2GNANFQOI) for the same.

## Decision
task/measure-contract is scrapped uncommitted; task/budget-labels carries the repointing.

## Why
budget-labels was finished with CI green before the two mains were reconciled; measure-contract had nothing committed. Merging both would have done the same edits twice.

## Consequences
Two gaps measure-contract found go to budget-labels' review: the deleted record's compositor and power rules were broader than the code enforces, and nothing records rob1's power profile or supply.
