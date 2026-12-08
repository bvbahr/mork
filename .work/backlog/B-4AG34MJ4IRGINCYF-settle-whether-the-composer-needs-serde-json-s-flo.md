---
created: 2026-12-08
---

# B-4AG34MJ4IRGINCYF Settle whether the composer needs serde_json's float_roundtrip

## Why
L-IQJ62FOFGMFMDSI4 says matching skelly's JavaScript floats bit for bit needed serde_json's float_roundtrip, but core/Cargo.toml enables only raw_value. The conformance test's 1e-11 tolerance (core/tests/actor_conformance.rs) would hide a one-ULP parse difference, so either the composer parses some doubles differently from the reference or the learning names a requirement that is not one.

## Notes
From the overarching review of 2026-12-08 (part 1, B2). Run the conformance fixtures with the feature on and off at zero tolerance on the parsed inputs; then enable it or correct the learning.
