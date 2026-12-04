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
script="$out/reload.janet" log="$out/reload.log"
# Swapped whole, so the client never loads half a file.
swap() { cat > "$script.new" && mv "$script.new" "$script"; }
swap < "$here/scripts/adversarial/infinite_loop.janet"
"$here/scripts/shot.sh" "$variant" "$out/reload.png" --script "$script" --seconds 2.5 > "$log" 2>&1 &
client=$!
step() { waitfor --file "$log" --contains "$1" --timeout 20s > /dev/null || echo "reload: no \"$1\" in $log"; }
step 'was interrupted after'
printf '(defn ui [vm]\n' | swap
step 'unexpected end of source'
swap < "$here/ui/main.janet"
wait "$client"
errors=$(grep -c -e '^ui script:' "$log" || true)
loads=$(grep -c -e "^panel: loaded $script" "$log" || true)
if grep -q 'was interrupted after' "$log" && grep -q 'unexpected end of source' "$log" && [ "$errors" -eq 2 ] \
    && [ "$loads" -eq 2 ]; then
    echo "reload: ok"
else
    echo "reload: FAILED, see $log"
    exit 1
fi
