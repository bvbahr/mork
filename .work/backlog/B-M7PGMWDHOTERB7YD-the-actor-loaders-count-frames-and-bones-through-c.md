---
created: 2026-12-09
priority: '3'
---

# B-M7PGMWDHOTERB7YD The actor loaders count frames and bones through content's helpers

## Why
One way per thing: content checks every count through between, within or at_least (D-P47MGYQK4IQPVQZO), but the actor loaders check their own: rig.rs's two "has no frames" checks, doll.rs's bone bounds by hand, and rigs.rs's bone bound worded otherwise and with no lower end. task/count-least's scope was core/src/content only.

## Notes
- rig.rs's frames checks become at_least("frames", n, 1); doll.rs's and rigs.rs's bone bounds become within("bones", n, MAX_BONES). Each maps the reason into its LoadError with the clip or file prefix, and the tests take the new wording. Amend D-P47M's loader bullet to say loaders outside content use the same number helpers as well as the same names.
- From overarching review 20.
