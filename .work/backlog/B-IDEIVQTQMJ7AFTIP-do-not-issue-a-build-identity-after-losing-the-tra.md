---
created: 2026-12-09
priority: '2'
---

# B-IDEIVQTQMJ7AFTIP Do not issue a build identity after losing the tracked-file list

## Why
A build's identity (scripts/stamp.sh, identity) is the tree of the files as they are, written from a throwaway index that starts as a copy of the real one. When the copy fails, or there is no index to copy, it starts empty, and its comment calls that "slower and as right". It is not: with the copied index `git add -A` keeps a tracked file that matches an ignore rule, and with an empty one it leaves that file out, so two contents of it give one stamp. scripts/build.sh compares the stamps taken before and after a build to refuse a checkout that changed while it built (D-APOFYGVUKEGASUON), and a measurement names its build by them (D-RD4M4XKIL3AKTVZI); on the fallback both can certify two source trees as the same build.

## Notes
From overarching review 6 (F1), 2026-12-09. Confirmed in a scratch repository: a tracked file `f` matched by `.gitignore`, written `one` then `two`, gives one tree from an empty index (4e46bc5 both times) and two from a copied one. mork tracks no such file today (`git ls-files -ci --exclude-standard` is empty), so the gap is latent.
- Fail the stamp when an existing index cannot be copied, or build the tracked-file list from an authoritative source (HEAD's tree, `git ls-files`) rather than an empty index; a missing index in a checkout is the same question.
- stamp-test covers a tracked file that matches an ignore rule on the fallback path.
- Correct the comment's "as right" with the fix.
