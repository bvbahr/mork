---
date: 2026-12-09
read_if:
  - you want a text constant from Rust in the generated C header
  - you put a per-target constant in the header
refs:
  - capi/cbindgen.toml
  - scripts/header.sh
---

# L-6NNIQQ2PYR65QPKL cbindgen 0.29.4 carries no text constant into the header; an integer under a cfg needs a [defines] entry

## Observation
On a scratch crate, cbindgen 0.29.4 skipped `&str`, `&CStr` and byte-string constants with "Unsupported literal
expression" and wrote nothing for them; integer and char constants came through. A `#[cfg(windows)]` integer
came out under `#if defined(_WIN32)` once `[defines] "windows" = "_WIN32"` was set.

## Why it matters
A text the client must agree with the core on cannot cross as a header constant: it crosses through a call
that writes it into a `MorkText` the client lends. A per-target number can cross in the one header that is
generated for both targets, given the mapping.
