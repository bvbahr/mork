#!/bin/sh
# Hot-reload check: starts on a runaway script, swaps in one that does not parse, then the real UI,
# each once the client's log shows it dealt with the one before. The log must show the interrupt
# and the parse error, then nothing more; the shot shows the Inventory window.
# `reload.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-normal}
render_shots "$variant" "$0" "$@"
mkdir -p "$out"
script="$out/reload.$script_ext" log="$out/reload.log"
# Swapped whole, so the client never loads half a file.
swap() { cat > "$script.new" && mv "$script.new" "$script"; }
swap < "$here/scripts/adversarial/infinite_loop.$script_ext"
# shot.sh becomes the client, so this is its pid. It is asked for its shot once the last step is
# seen; the seconds only bound a run whose step never comes.
start_logged "$log" "$here/scripts/shot.sh" "$variant" "$out/reload.png" --script "$script" --seconds 60
client=$!
step() { log_wait "$log" "$1" "$2" 30 || echo "reload: no \"$1\" in $log"; }
step 'was interrupted after' 1
printf '%s\n' "$broken_script" | swap
step "$broken_error" 1
swap < "$here/ui/main.$script_ext"
step "panel: loaded $script" 2
ask_for_shot "$client"
wait "$client"
errors=$(grep -c -e '^ui script:' "$log" || true)
loads=$(grep -c -e "^panel: loaded $script" "$log" || true)
if grep -q 'was interrupted after' "$log" && grep -q -F "$broken_error" "$log" && [ "$errors" -eq 2 ] \
    && [ "$loads" -eq 2 ]; then
    echo "reload: ok"
else
    echo "reload: FAILED, see $log"
    exit 1
fi
