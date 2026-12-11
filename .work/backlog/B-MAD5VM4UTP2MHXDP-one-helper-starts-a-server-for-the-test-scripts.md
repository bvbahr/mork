---
created: 2026-12-08
---

# B-MAD5VM4UTP2MHXDP One helper starts a server for the test scripts, on the set and with the limits each scenario names

## Why
Four scripts start a server, three ways: env.sh's server_start (the base set, one session), client-test.sh's start_server (a content folder), window-ui.sh's serve (a set name), and ui-screen.sh inline. One way of doing one thing is a pillar, and the content slice made the split visible: one takes a folder, one a set name, one neither. The scripts around those starts also restate limits content and the suite already say, read logs before they exist, and run the C client's session scenarios on the base set, where a retune of the base set can move or break them (D-4YGMDV6C6WHJW46H).

## Notes
From the second overarching review of 2026-12-08 (part 3, P7). One helper in scripts/env.sh taking the log, the sessions, the address and a set name, which the others call. Merged from B-2PRVVZVPUYUSL6TN, B-J4DBWMZU4UB7D243 and B-AYIYTW7QWW5E52KW.
- task/pitch and task/doll-proportions each extend env.sh's server_start the same way (`server_start <log> [seconds [set [sessions]]]`, with stop_on_exit), and doll-proportions moves ui-screen.sh onto it. Left after both merge: client-test.sh's start_server and window-ui.sh's serve.
- client-test.sh's `timeout 60`s around its servers and clients take their limit from content or the suite's own limits, through the helper's time limit. The Xvfb screen size is window_client's in scripts/env.sh, a mechanism's bound for the largest window, and stays.
- Nothing reads a server or client log before the file exists: client-test.sh reads server-*.log and client-killed.log right after starting the process and prints a harmless "cannot open" line that reads like a failure (seen in the asan variant and by identity-followups for client-killed.log and the backgrounded client).
- Each client-test.sh scenario names its set at the helper call: those about how a session starts and ends on the test set (or an overlay of it); those that measure or show the base set's world stay on it and say why beside the line. Today every scenario runs on base or an overlay of it (short-view-distance, skewed, scenario).
- Absorbed by harness step 2 (B-TFJJWMMNKLCORSTS): the harness's supervisor meets it by construction (task/harness-language).
- client-test.sh's start_server and window-ui.sh's serve still wait the full ten seconds on a server that died; server_log_address stops at once when given the server's pid, which the one helper would pass (task/gate-startup).
