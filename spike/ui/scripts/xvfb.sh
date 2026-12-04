#!/bin/sh
# Runs a command under one virtual X server that every shot inside it shares: parallel shots each
# starting their own with `xvfb-run -a` race for the same display number. Shots come here only on
# a host with no hardware GPU (env.sh's render_shots). `xvfb.sh <command...>`
set -eu
if [ -n "${SHOT_DISPLAY:-}" ]; then exec "$@"; fi
# shellcheck disable=SC2016 # $DISPLAY is xvfb-run's, expanded inside
exec xvfb-run -a -s "-screen 0 1024x768x24" sh -c 'SHOT_DISPLAY=$DISPLAY exec "$@"' xvfb.sh "$@"
