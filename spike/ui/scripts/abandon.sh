#!/bin/sh
# Bound on abandoned VMs: saves a script that hangs inside one C call four times over, then the
# real UI, each once the client's log shows it dealt with the one before. The log must show three
# abandonments and no fourth; the shot shows the last good list, greyed out, under "UI scripts
# are off". `abandon.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-normal}
render_shots "$variant" "$0" "$@"
mkdir -p "$out"
script="$out/abandon.janet" log="$out/abandon.log"
# Swapped whole, so the client never loads half a file.
swap() { cat > "$script.new" && mv "$script.new" "$script"; }
swap < "$here/ui/main.janet"
"$here/scripts/shot.sh" "$variant" "$out/abandon.png" --script "$script" --seconds 5 > "$log" 2>&1 &
client=$!
step() { waitfor --file "$log" --contains "$1" --timeout 20s > /dev/null || echo "abandon: no \"$1\" in $log"; }
step "panel: loaded $script"
for round in 1 2 3; do
    { cat "$here/scripts/adversarial/eq_dag_hang.janet"; echo "# round $round"; } | swap
    step "abandoned its thread ($round of 3)"
done
# With scripts off, no thread is left to read the file: these must go unseen for the rest of the run.
{ cat "$here/scripts/adversarial/eq_dag_hang.janet"; echo "# round 4"; } | swap
swap < "$here/ui/main.janet"
wait "$client"
if grep -q 'abandoned its thread (3 of 3)' "$log" && ! grep -q '(4 of' "$log"; then
    echo "abandon: ok"
else
    echo "abandon: FAILED, see $log"
    exit 1
fi
