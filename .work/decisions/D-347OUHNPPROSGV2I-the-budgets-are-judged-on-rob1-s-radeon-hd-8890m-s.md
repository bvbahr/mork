---
status: accepted
date: 2026-12-10
read_if:
  - you deploy a measured run to the reference machine
  - you compare a frame or GPU figure with a budget
  - you set up a build host's deploy env
refs:
  - scripts/deploy.sh
  - .work/decisions/D-RU5OXNOXJ2EKDEIZ-rob1-stays-the-reference-machine-and-builds-nothin.md
---

# D-347OUHNPPROSGV2I The budgets are judged on rob1's Radeon HD 8890M, selected by DRI_PRIME=1

## Context
rob1, the reference machine (D-RU5OXNOXJ2EKDEIZ), has an Intel HD 530 and a Radeon HD 8890M. The budgets (D-CBCY4M2MH23FPM7A) were set on the Radeon, but runs deployed from the new build host drew on the HD 530, the default, so limits' trials and the budgets measured different GPUs; overarching review 24 found the records left it open which applies.

## Decision
The owner (2026-12-10, review 24's sheet): the frame and GPU budgets are judged on the Radeon. A build host's deploy env for rob1 sets `DRI_PRIME=1` beside its display (MORK_DEPLOY_ENV, deploy.sh's header), and a measured run's renderer line names the Radeon (`AMD VERDE radeonsi`).

## Why
The budgets were set on the Radeon, so judging there compares like with like. Re-judging every budget on the HD 530 would set a second, weaker target; running both would double the time on rob1 for a figure nothing is judged against.

## Consequences
Figures drawn on the HD 530 before this (limits' first trials) are evidence, not judgements against a budget. The deploy env is the host's untracked config, so a new build host must set it again. Whether the GPU and memory budgets apply yet is a separate question from which GPU judges them.
