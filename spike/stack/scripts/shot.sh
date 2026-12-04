#!/bin/sh
# Runs the windowed client headless under a virtual X server against two fresh servers and
# saves a screenshot of the finished flow: `shot.sh <out.png>`.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/servers.sh"
png=$1
mkdir -p "$(dirname "$png")"

start_server linux a 4 16
start_server linux b 16 128
status=0
timeout 60 xvfb-run -a -s "-screen 0 1280x720x24" "$out/linux/client-window" --shot "$png" "$a_addr" "$b_addr" \
    || status=$?
wait_server a
wait_server b
[ "$status" -eq 0 ] || { echo "FAIL: window client exited with $status" >&2; exit 1; }
echo "shot saved to $png"
