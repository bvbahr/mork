---
date: 2026-12-04
read_if:
  - you port numeric code from JavaScript to Rust
  - a conformance test differs in the last bits
refs:
  - spike/actors/core/src/raw.rs
---

# L-IQJ62FOFGMFMDSI4 Matching JavaScript floats bit for bit in Rust needs file-ordered maps, round-trip float parsing and the same operation order

## Observation
Holding the composer port to fixtures from skelly-assets' JavaScript within 1e-11 needed three things: maps that keep file order (serde sorts keys otherwise), serde_json's float_roundtrip to parse doubles as JavaScript does, and the reference's operation order (degrees to radians as deg*PI/180, lerp as a*(1-t)+b*t).

## Why it matters
Each mismatch looks like a composer bug of the same size, so these are the first things to rule out when a port drifts.
