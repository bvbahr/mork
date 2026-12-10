#!/usr/bin/env bash
# The Rust tests' times of a suite run against main's (D-XZPKTZAKR3B25SHE): `suite-times.sh <junit>`,
# the report test.sh's rust tests step wrote, held against those of main's last CI runs that passed,
# up to five, as Markdown on stdout (`harness suite-times`), which ci.yml writes to its job summary
# and its log.
# Main's reports are the `junit-linux` artifacts ci.yml keeps; a run that kept none, as runs before
# the artifact did not, is left out and said so in the log. Any other failure to read main's runs
# leaves them out too, and is said in the summary as well, and fails the script once the summary is
# out, so that a comparison gone dark shows. Needs gh, signed in to the repository's GitHub.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
[ "$#" -eq 1 ] || { echo "usage: suite-times.sh <junit>" >&2; exit 2; }
[ -s "$1" ] || { echo "suite-times: no report at $1: the rust tests did not run" >&2; exit 1; }
junit=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
# gh names the repository after the checkout's remote.
cd "$here"
main_reports=$run_dir/main-junit
rm -rf "$main_reports"
mkdir -p "$main_reports"
against=() unread=()
# Newest first, as gh lists them. A run of main this one is, still going, has not passed yet.
if ! runs=$(gh run list --workflow ci.yml --branch main --status success --limit 5 --json databaseId \
    --jq '.[].databaseId' 2>&1); then
    unread+=("main's runs, which gh could not list: $runs")
    runs=
fi
for run in $runs; do
    if said=$(gh run download "$run" --name junit-linux --dir "$main_reports/$run" 2>&1); then
        against+=("$main_reports/$run/junit.xml")
    elif [ "$said" = "no artifact matches any of the names or patterns provided" ]; then
        echo "suite-times: main's run $run kept no test times" >&2
    else
        unread+=("main's run $run, which gh could not download: $said")
    fi
done
harness suite-times "$junit" "${against[@]}"
[ "${#unread[@]}" -gt 0 ] || exit 0
printf '\nLeft out, unread:\n\n'
for what in "${unread[@]}"; do
    printf -- '- %s\n' "$what"
    echo "suite-times: $what" >&2
done
exit 1
