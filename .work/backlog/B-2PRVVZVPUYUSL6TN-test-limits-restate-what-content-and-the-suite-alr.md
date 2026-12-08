---

---

# B-2PRVVZVPUYUSL6TN Test limits restate what content and the suite already say

## Why
A number in a test script that content or the suite's budget already decides can disagree with it, the drift the pillars forbid.

## Notes
client-test.sh's `timeout 60` around its servers and clients is such a number. The Xvfb screen size no longer sits in play.sh; it is window_client's in scripts/env.sh, a mechanism's bound for the largest window. Derive the timeout from content or the suite's own limits.
