#!/usr/bin/env bash
# Trial town-cost driver (U-WB2EKVRLZREYLTEB): runs the town variants across all five viewpoints
# under measured settings (128 m H / 48 m V, coarse 48/96 m) and/or shipped settings
# (128 m H / 96 m V, coarse 72/96 m). Usage: town-cost.sh [measured|shipped|all] [variant] [viewpoint]
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"

mode=${1:-all}
only_variant=${2:-}
only_viewpoint=${3:-}

case "$mode" in
    measured) settings="m" ;;
    shipped) settings="s" ;;
    all) settings="m s" ;;
    *) echo "usage: town-cost.sh [measured|shipped|all] [variant] [viewpoint]" >&2; exit 2 ;;
esac

variants="full flat half ext48"
viewpoints="street-day street-night walk roof outside"
if [ -n "$only_variant" ]; then variants=$only_variant; fi
if [ -n "$only_viewpoint" ]; then viewpoints=$only_viewpoint; fi

budget_run_display town-cost

base_run_dir=$run_dir
shots_out=$base_run_dir/town-cost-shots
mkdir -p "$shots_out"

summary=$base_run_dir/town-cost-summary.txt
: > "$summary"

extract_timing() {
    local log=$1 name=$2 field=$3
    awk -v n="$name" -v f="$field" '
        $1 == "timing" && $2 == n {
            for (i = 1; i <= NF; i++) {
                if ($i == f && i + 1 <= NF) {
                    val = $(i + 1)
                    gsub(/,$/, "", val)
                    print val
                    exit
                }
            }
        }
    ' "$log"
}

for s in $settings; do
    for v in $variants; do
        for vp in $viewpoints; do
            set_name="town-cost-$s-$v-$vp"
            sub_dir="$base_run_dir/town-cost/$s/$v-$vp"
            mkdir -p "$sub_dir"
            began=$(date +%s)
            status=0
            if [ "$vp" = "walk" ]; then
                run_dir=$sub_dir harness run town-walk 600 "$set_name" || status=$?
                client_log="$sub_dir/town-walk-client.log"
                shot_src="$sub_dir/town-walk-eyes.png"
            else
                run_dir=$sub_dir harness run frame-unsynced "$set_name" || status=$?
                client_log="$sub_dir/frame-unsynced-client.log"
                shot_src="$sub_dir/frame-unsynced-viewpoints/$vp.png"
            fi
            run_dir=$base_run_dir
            elapsed=$(($(date +%s) - began))
            echo "town-cost: $set_name took ${elapsed}s, exit $status"
            [ "$status" -eq 0 ] || exit "$status"
            if [ -f "$shot_src" ]; then
                cp "$shot_src" "$shots_out/$s-$v-$vp.png"
            fi
            gt_p50=$(extract_timing "$client_log" "gpu-terrain" "p50")
            gt_p99=$(extract_timing "$client_log" "gpu-terrain" "p99")
            g_p99=$(extract_timing "$client_log" "gpu" "p99")
            f_p99=$(extract_timing "$client_log" "frame" "p99")
            tm1=$(grep -m1 '^town-metrics: quads ' "$client_log" || true)
            tm2=$(grep -m1 '^town-metrics: levels ' "$client_log" || true)
            printf '%-26s | gpu-terrain p50=%-10s p99=%-10s | gpu p99=%-10s | frame p99=%-10s | %s | %s\n' \
                "$set_name" "${gt_p50:-?}" "${gt_p99:-?}" "${g_p99:-?}" "${f_p99:-?}" "$tm1" "$tm2" >> "$summary"
        done
    done
done

echo "=== town-cost summary ==="
cat "$summary"
