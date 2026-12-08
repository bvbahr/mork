---
created: 2026-12-08
priority: '2'
---

# B-F6YTIXB3WYRK4P3T CI runs on pushes to main and by dispatch only, not on pull requests

## Why
D-SC4FSQVV67QKFLLA has CI run on pushes to main and by dispatch on a branch rather than through a pull request, but .github/workflows/ci.yml keeps the pull_request trigger and keys its concurrency group on the pull request number, a path the decision rules out.

## Notes
From the second overarching review of 2026-12-08 (part 1, code against record). Remove the trigger and key the group on github.ref; the header comment that says "anything else arrives as a pull request" is task/review-doc-fixes'.
