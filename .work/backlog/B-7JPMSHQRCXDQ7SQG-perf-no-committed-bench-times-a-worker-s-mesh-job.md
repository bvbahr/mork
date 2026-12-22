---
created: 2026-12-22
---

# B-7JPMSHQRCXDQ7SQG perf: no committed bench times a worker's mesh job on sloped ground

## Why
The benches of the mesher time unsloped ground, so the 2.6 % that task/worker-scratch cost and won back on slopes showed only in a throwaway bench. The next change to the slopes or the worker has nothing to compare with.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
perf. A bench of the whole job a worker runs (light, mesh, gather into fixed lists) on marked ground, beside the existing ones.
