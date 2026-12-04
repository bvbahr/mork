#!/bin/sh
# Stop hook: Claude may not end a turn while dev-proc check fails.
# Exit 2 hands the problems back to Claude; a second stop in a row passes, so an unfixable problem cannot loop.
command -v chirp >/dev/null 2>&1 || exit 0
if jq -e '.stop_hook_active == true' >/dev/null 2>&1; then exit 0; fi
if out=$(chirp ~/.agents/skills/dev-proc/scripts/dev-proc.janet check 2>&1); then exit 0; fi
printf 'dev-proc check fails; fix it before ending the turn:\n%s\n' "$out" >&2
exit 2
