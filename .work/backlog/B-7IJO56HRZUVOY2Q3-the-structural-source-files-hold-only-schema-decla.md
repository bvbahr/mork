---
created: 2026-12-09
priority: '2'
---

# B-7IJO56HRZUVOY2Q3 The structural source files hold only schema, declaration and hashing

## Why
Any byte of the six structural source files moves STRUCTURAL_SCHEMA_DIGEST, and once saves are keyed by the structural identity, every such edit refuses worlds. About 25 commits touched those files against 5 real schema changes; D-2SMYAVH65PNJUJ37, D-D6P6OYIFXHKOTV7Z and D-276Z5EFVMZJ73CIW all say an edit that changes nothing stored must not cost a world.

## Notes
- From task/schema-identity. The six files hold only schema, declaration and hashing: validators, helpers and tests move to sibling files (validate delegating out, mod tests in its own file), so the digest moves on a schema change and seldom otherwise; D-2SMY's rule (fields declared where the type is) holds.
- Required before the save slice.
