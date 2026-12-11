#!/usr/bin/env bash
# The daily run of the measured scenarios on main (D-XZPKTZAKR3B25SHE), `scenarios-daily.sh`, which
# the build host's systemd user timer starts in a checkout of main kept for it alone, and
# `scenarios-daily.sh --install`, which writes that timer and its service for this checkout and says
# how to start it. Each round asks the results store what it owes (`harness scenarios due`): a
# confirmation of a main-line run that was flagged or failed, which runs that run's commit again
# before anything is filed; a retry of a void one; a run of main's head when a commit since a
# scenario's coverage cursor changed what it measures; or nothing, when every one since changed
# only records and documents, or the day's runs reached their cap. Each run is a deploy of a
# worktree of the commit, which deploy.sh records as a main-line run. A run that ends neither
# passed, failed nor void is broken, which only a fix mends: the day stops there.
# The host's config gives what deploy.sh and scenarios-record.sh read, MORK_SCENARIOS_STORE among it.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

if [ "${1:-}" = --install ]; then
    units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
    mise=$(command -v mise) || { echo "scenarios-daily: the timer runs through mise, which is not on PATH" >&2; exit 2; }
    mkdir -p -- "$units"
    cat > "$units/mork-scenarios.service" << EOF
[Unit]
Description=mork's daily run of the measured scenarios on main

[Service]
Type=oneshot
WorkingDirectory=$here
ExecStartPre=/usr/bin/git -C $here pull -q --ff-only
ExecStart=$mise x -C $here -- $here/scripts/scenarios-daily.sh
EOF
    cat > "$units/mork-scenarios.timer" << EOF
[Unit]
Description=mork's daily run of the measured scenarios on main

[Timer]
OnCalendar=*-*-* 03:00
Persistent=true

[Install]
WantedBy=timers.target
EOF
    echo "scenarios-daily: wrote $units/mork-scenarios.service and .timer; start them with"
    echo "  systemctl --user daemon-reload && systemctl --user enable --now mork-scenarios.timer"
    exit 0
fi

store=${MORK_SCENARIOS_STORE:?scenarios-daily: MORK_SCENARIOS_STORE names the results store}
[ -z "$(git -C "$here" status --porcelain)" ] \
    || { echo "scenarios-daily: $here has changes of its own; the daily run measures main only" >&2; exit 2; }
git -C "$here" fetch -q origin
head=$(git -C "$here" rev-parse origin/main)
! git -C "$store" rev-parse --is-inside-work-tree > /dev/null 2>&1 || git -C "$store" pull -q --rebase

work=$out/scenarios-daily
while :; do
    due=$(harness scenarios due "$store" "$head")
    echo "scenarios-daily: $due"
    read -r what id commit run <<< "$due"
    confirms=
    case $what in
        skip: | capped:) exit 0 ;;
        confirm) confirms=$id ;;
        *) commit=$head run=scenarios ;;
    esac
    git -C "$here" worktree remove --force "$work" 2> /dev/null || true
    git -C "$here" worktree add -q --detach "$work" "$commit"
    status=0
    MORK_SCENARIOS_KIND=main MORK_SCENARIOS_CONFIRMS=$confirms "$work/scripts/deploy.sh" main "$run" || status=$?
    git -C "$here" worktree remove --force "$work"
    case $status in
        0 | 1 | 3) ;;
        *) echo "scenarios-daily: $run of $commit is broken (exit $status), which a rerun does not mend" >&2; exit "$status" ;;
    esac
done
