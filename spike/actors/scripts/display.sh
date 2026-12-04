#!/bin/sh
# Runs the client on the host's display: `display.sh [--headless] <command...>`. On a host with
# none, a command marked --headless (one that needs no window) renders on the GPU through EGL,
# given --headless itself, so its numbers are the hardware's; when the host has no such GPU (the
# client's exit code 3), or the command needs a window, it runs under a virtual X server, whose GPU
# is software (llvmpipe).
set -eu
headless=no
if [ "${1:-}" = --headless ]; then
    headless=yes
    shift
fi
if [ -n "${DISPLAY:-}" ]; then exec "$@"; fi
if [ "$headless" = yes ]; then
    echo "display: none; rendering headless on a GPU through EGL" >&2
    status=0
    "$@" --headless || status=$?
    [ "$status" -eq 3 ] || exit "$status"
    echo "display: no GPU for headless EGL; falling back to Xvfb" >&2
fi
echo "display: running under Xvfb, whose GPU is software (llvmpipe)" >&2
exec xvfb-run -a -s "-screen 0 1600x900x24" "$@"
