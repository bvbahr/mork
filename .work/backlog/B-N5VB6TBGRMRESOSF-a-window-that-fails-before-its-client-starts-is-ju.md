---
created: 2026-12-09
priority: '3'
---

# B-N5VB6TBGRMRESOSF A window that fails before its client starts is judged by the gate

## Why
window_client (scripts/env.sh) returns before it sets render_path or writes its log when content is missing or the display will not wake. frames.sh and ui-screen.sh then die on the unset variable with the stamp unended; play.sh's shot stops on a missing log, or stamps the GPU line of an earlier shot's log. D-V5L3RY3OGNJDL3DT has the verdict come before the client's failure, and the harness's stamp_end already stamps such a run headless.

## Notes
window_client sets render_path empty and truncates its log before its first return; play.sh drops its `${render_path:-}` guards, so the three callers read alike. Tests: a failed wake with no log, and with an earlier log naming a GPU, both reach the verdict stamped headless. Same contract and call sites as B-QCG4VN2KZZ4TX5TD: do them in one unit. From overarching review 21.
