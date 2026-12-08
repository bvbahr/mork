---
status: accepted
date: 2026-12-04
read_if:
  - you set or check a performance budget
  - you measure frame, tick or memory costs
  - a criterion names a machine to measure on
refs:
---

# D-RT4GMB2MWNBOLGCO The reference machine is rob1: an old Radeon laptop that agents measure on without the owner

## Context
The founding plan named turd1, the owner's daily-driver laptop with Iris Xe graphics, as the reference: hundreds of actors must be smooth on it. Measuring there needs the owner at the keyboard, so every number waited on them. During the founding spikes the owner offered rob1, a laptop with an i7-6820HQ and a discrete Radeon HD 8890M (2013, Mesa radeonsi), which agents can reach and run headless on their own.

## Decision
- rob1 is the reference machine: budgets are set and checked there, and criteria that name a machine mean rob1.
- turd1 stays a second data point, measured when the owner runs it.

## Why
- Measurements that need the owner happen rarely, so gaps would be found late; on rob1 every unit can measure as it goes.
- rob1 is the weaker GPU of the two (the spike's terrain pass read 6.4 ms on rob1 against 1.3 ms on turd1, and on rob1's Radeon it is slower still, L-GD2FKL5WRNUN7H5R), so a budget that holds there holds on the owner's laptop.

## Consequences
- Budgets are set on rob1's numbers, which are harsher; terrain and crowd costs already need work there (B-32BZUWP7VQ3M5PNZ, B-H4A3HQP4RZLBSDJG).
- The owner may still adjust what frame the reference must hold.
