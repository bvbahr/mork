---
created: 2026-12-14
---

# B-YAKZ5NKRO6XTXG6J End the session on input sequence exhaustion in CoreApi::enqueue

## Why
`Pilot::receive` (`server/src/pilot.rs`), `Predictor` (`core/src/predict.rs`), and `BuildOutcome` spans (`core/src/protocol.rs`) order `seq: u32` strictly numerically without modular wrap, and `slice/predict-walk/DESIGN.md` requires ending the session rather than reusing an exhausted sequence (matching `Pilot::relocate` and `Sim::place`, which use `checked_add(1)`). `CoreApi::enqueue` (`capi/src/state.rs#enqueue`) still computes `wrapping_add(1).max(1)`, wrapping `u32::MAX` back to `1`, which causes `Pilot::receive` to drop every later input as `Received::Repeat` and `Predictor::record` to fence permanently at `u32::MAX`.

## Done-when
- `capi/src/state.rs#enqueue` replaces `wrapping_add(1).max(1)` with `checked_add(1)` and ends the session cleanly on sequence exhaustion.
- A unit test starting at `input_seq == u32::MAX` proves sequence exhaustion ends the session cleanly without wrapping or reusing a sequence number.

## Notes
- Filed from overarching review 46, finding 2 (`review-overarching-2026-12-14.md`); may be folded into open `slice/predict-walk` or `slice/predict-build` before close.
