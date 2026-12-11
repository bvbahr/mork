#!/usr/bin/env bash
# The never-darker check's own test (slice/night, task 5), not a scenario: `darkened.sh terrain|actors` runs a
# check run whose shaders darken that part's light on purpose (frames.sh's frames_check_darken), the terrain by
# day (sky.sh day's set) or the watched player lit by its glowstick at night (glow.sh glow's), and passes only
# when the check fails that run for a pixel drawn darker than the sim: a check that passes it would pass a
# shader that darkens the light. bundle-run.sh's runs darkened-terrain and darkened-actors.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    terrain) darkened_set=day ;;
    actors)
        darkened_set=glow
        frames_seats=("")
        ;;
    *) echo "usage: darkened.sh terrain|actors" >&2; exit 2 ;;
esac
frames_check=1
frames_check_darken=$1
# The run is expected to fail, but only at its verdict: in a subshell of its own with errexit on, as a `||`
# after it would turn errexit off within it.
set +e
(
    set -e
    frames_run "darkened-$1" "$darkened_set" 300 synced
)
darkened_status=$?
set -e
darkened_log=$run_dir/darkened-$1-client.log
if [ "$darkened_status" -eq 0 ]; then
    echo "the light check passed a run whose $1 was darkened on purpose" >&2
    exit 1
fi
grep -E '^check: viewpoint .*, [1-9][0-9]* darker, ' "$darkened_log" \
    || { echo "the darkened run failed (status $darkened_status), but not for a darker pixel" >&2; exit 1; }
echo "darkened: the light check failed the run whose $1 was darkened"
