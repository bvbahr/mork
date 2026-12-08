---
created: 2026-12-08
---

# B-EHWLN2EK7V5OOUNC stamp-test can read two same-size edits in one second as clean

## Why
scripts/stamp-test.sh checks the checkout's identity by rewriting one file with same-size contents in quick succession; the throwaway index stamp.sh copies from the real one keeps the files' stat data, so, likely through git's racy-clean check, an edit of the same size inside the same second can be taken for unchanged.

## Notes
scripts/stamp.sh#identity, scripts/stamp-test.sh. Make the test's edits differ in size, or have identity refresh the throwaway index (`git update-index --really-refresh`) before it writes the tree; then show the race no longer reads clean.
