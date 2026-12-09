---
date: 2026-12-09
read_if:
  - you measure on a laptop
  - you change the stamp's power part (tools/harness/src/machine.rs `power`)
refs:
  - tools/harness/src/machine.rs#power
---

# L-AHDU7P6UGMQZ33RI A laptop's power profile and supply are stamp parts; USB-C supplies read as no mains

## Observation
A laptop's power is a stamp part like the governor: platform_profile and the mains supply move CPU timings, so a profile or supply that changes during a run makes it unknown. The supply is read from `Mains` entries only: a machine charged over USB-C names its supply `USB` and reads "no mains described", as a desktop does.

## Why it matters
Measuring on a laptop (the reference machine, D-I3IQ65MTM54VNXKW) needs both recorded; `power` needs the USB type too before such a laptop is measured.
