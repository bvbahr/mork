#!/bin/sh
# Runs a command on the host's display, or under a virtual X server when there is none, so the
# client's runs work at a desk and on a headless host alike. `display.sh <command...>`
set -eu
if [ -n "${DISPLAY:-}" ]; then exec "$@"; fi
echo "display: none; running under Xvfb, whose GPU is software (llvmpipe)" >&2
exec xvfb-run -a -s "-screen 0 1600x900x24" "$@"
