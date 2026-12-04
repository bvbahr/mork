#!/bin/sh
# Runs the client: `display.sh [--headless] <command...>`. A command marked --headless, one that
# needs no window, renders offscreen on the host's hardware GPU through EGL whenever it has one,
# display or not, since a composited desktop paces a window to its refresh and its numbers would be
# the compositor's. Only with no hardware GPU (the client's exit code 3) does it take a window: the
# host's display, or a virtual X server, whose GPU is software (llvmpipe), told --fallback so its
# report says so. A command that needs a window takes the display, or the virtual X server.
set -eu
headless=no
if [ "${1:-}" = --headless ]; then
    headless=yes
    shift
fi
if [ "$headless" = yes ]; then
    echo "display: rendering headless on a hardware GPU through EGL" >&2
    status=0
    "$@" --headless || status=$?
    [ "$status" -eq 3 ] || exit "$status"
    if [ -n "${DISPLAY:-}" ]; then
        echo "display: no hardware GPU for headless EGL; rendering in a window on $DISPLAY" >&2
        exec "$@"
    fi
    echo "display: no hardware GPU for headless EGL and no display; falling back to Xvfb's software GPU" >&2
    exec xvfb-run -a -s "-screen 0 1600x900x24" "$@" --fallback
fi
if [ -n "${DISPLAY:-}" ]; then exec "$@"; fi
echo "display: none; running under Xvfb, whose GPU is software (llvmpipe)" >&2
exec xvfb-run -a -s "-screen 0 1600x900x24" "$@"
