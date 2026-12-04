#!/bin/sh
# Races between the render and script threads show up where they meet: events and intents,
# reload, interrupt and abandonment. `tsan.sh <out dir>` runs those paths in the TSan build and counts its reports.
set -u
. "$(dirname "$0")/env.sh"
render_shots tsan "$0" "$@"
out=$1
run_env=""
mkdir -p "$out"
run() {
    name=$1
    shift
    # shellcheck disable=SC2086 # run_env is an assignment or nothing
    env $run_env timeout -s KILL 120 "$here/scripts/shot.sh" tsan "$out/$name.png" "$@" > "$out/$name.log" 2>&1
    echo "$name: exit $?, $(grep -c 'WARNING: ThreadSanitizer' "$out/$name.log") TSan reports"
}
run click --click drop
run inventory_drop --script "$here/ui/inventory.$script_ext" --hud "$here/ui/hud.$script_ext" --open-inventory \
    --drop pockets:0:0,backpack:3:3
run_env=""
for script in infinite_loop load_loop alloc_bomb; do
    run "$script" --script "$here/scripts/adversarial/$script.$script_ext" --frames 2000
done
# The one that hangs inside a C call, which TSan sees the abandonment of.
run_env=$hang_env
run "$hang_case" --script "$here/scripts/adversarial/$hang_case.$script_ext" --frames 2000
run_env=""
run drop_loop --script "$here/scripts/adversarial/drop_loop.$script_ext" --frames 2000 --drop a,b
