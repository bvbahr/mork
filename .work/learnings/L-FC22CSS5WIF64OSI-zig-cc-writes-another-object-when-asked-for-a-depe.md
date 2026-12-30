---
date: 2026-12-29
read_if:
  - you list the headers a C file reads, or add -MD or -MMD to a compile
  - you keep compiled objects between builds
refs:
  - scripts/objects.sh#compile_one
---

# L-FC22CSS5WIF64OSI zig cc writes another object when asked for a dependency file

## Observation
`zig cc` (0.17.1) given `-MD` writes a different object than without it: the same source, target and flags came to 3,200 bytes without and 2,992 with it, on 2026-12-29. gcc writes the same bytes either way. So the usual way to learn which headers a C file reads, a by-product of its compile, changes what ships under zig.

A separate pass with `-M` lists the headers and leaves the object alone. It costs a preprocessor run for each file that is compiled, and none for a file that is left alone.

## Why it matters
An object kept from an earlier build has to be the one an empty build folder gives, byte for byte: that is how `scripts/objects-test.sh` judges the keeping. With `-MD` in the flags, adding or dropping it later would change every program for no reason in the sources.
