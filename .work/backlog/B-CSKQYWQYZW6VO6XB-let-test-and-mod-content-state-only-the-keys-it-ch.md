---
created: 2026-12-04
---

# B-CSKQYWQYZW6VO6XB Let test and mod content state only the keys it changes

## Why
The foundation's abrupt-end scenario needs one server value changed (a 2 s idle timeout), but content files are whole-file only, so scripts/test-content/server.json restates the whole of content/server.json. The typed-moddability pillar names restating content a defect in the mechanism, and a test now compares the two files minus the changed keys to stop drift meanwhile.

## Notes
Belongs to the moddable milestone's layering design: an overlay that names only its keys, checked against the same types. When it lands, the test content becomes a one-key overlay and the comparison test goes.
