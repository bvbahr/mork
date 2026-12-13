---
status: proposed
date: 2026-12-12
read_if:
  - considering a tolerance for isolated actors-pump spikes
refs: []
---

# D-JVNQJB5E4K65TZ52 Count frames over 3 ms at 192 and 256 actors instead of judging the maximum

## Context
At 192 and 256 actors, one expensive frame can fail a run whose p99 holds. A maximum alone cannot distinguish one such frame from many.

## Decision
Rejected proposal: the owner ruled instead to keep the single worst-frame rule and investigate the spikes (`D-NDLPFZEBKPAENHEZ`, `B-Y2USTBOURUFGQ3NX`), rather than judging 192 and 256 actors by a count of frames over 3 ms.

## Why
A count could distinguish isolated spikes from recurring hitches that a percentile hides. It would also admit hitches the present rule excludes. Eight breaches in 40,000 isolated pumps at 256 are not a calibrated frame allowance.

## Consequences
Not adopted (`D-NDLPFZEBKPAENHEZ` governs). The single worst frame counts and 128 remains the working reference while `B-Y2USTBOURUFGQ3NX` investigates the spikes. Reopening a frame allowance would require the owner to define the systems, allowance or rate, window and repeated-run rule before measurement and amend `D-CBCY4M2MH23FPM7A`.
