#!/bin/sh
# Bound on abandoned VMs: saves a script that hangs inside one C call four times over, then the
# real UI, each once the client's log shows it dealt with the one before. The log must show three
# abandonments and no fourth; the shot shows the last good list, greyed out, under "UI scripts
# are off". `abandon.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-normal}
[ -n "$hang_case" ] || { echo "abandon: not applicable, $ui_host has no hang inside one C call"; exit 0; }
render_shots "$variant" "$0" "$@"
mkdir -p "$out"
script="$out/abandon.$script_ext" log="$out/abandon.log"
hang="$here/scripts/adversarial/$hang_case.$script_ext"
# Swapped whole, so the client never loads half a file.
swap() { cat > "$script.new" && mv "$script.new" "$script"; }
swap < "$here/ui/main.$script_ext"
# shot.sh becomes the client, so this is its pid. It is asked for its shot once the last step is
# done; the seconds only bound a run whose step never comes.
start_logged "$log" "$here/scripts/shot.sh" "$variant" "$out/abandon.png" --script "$script" --seconds 60
client=$!
step() { log_wait "$log" "$1" 1 30 || echo "abandon: no \"$1\" in $log"; }
step "panel: loaded $script"
for round in 1 2 3; do
    { cat "$hang"; echo "$comment round $round"; } | swap
    step "abandoned its thread ($round of 3)"
done
# With scripts off, no thread is left to read the file, so these two go unseen: there is no
# fourth abandonment to wait for, and no load.
{ cat "$hang"; echo "$comment round 4"; } | swap
swap < "$here/ui/main.$script_ext"
ask_for_shot "$client"
wait "$client"
if grep -q 'abandoned its thread (3 of 3)' "$log" && ! grep -q '(4 of' "$log"; then
    echo "abandon: ok"
else
    echo "abandon: FAILED, see $log"
    exit 1
fi
