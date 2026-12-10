#!/usr/bin/env bash
# The Rust tests' times of a suite run against main's (D-XZPKTZAKR3B25SHE): `suite-times.sh <junit>`,
# the report test.sh's rust tests step wrote, held against those of main's last CI runs that passed,
# up to five, as Markdown on stdout (`harness suite-times`), which ci.yml writes to its job summary.
# Main's reports are the `junit-linux` artifacts ci.yml keeps; a run that kept none, as runs before
# the artifact did not, is left out and said so. Needs gh, signed in to the repository's GitHub.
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
# Newest first, as gh lists them. A run of main this one is, still going, has not passed yet.
runs=$(gh run list --workflow ci.yml --branch main --status success --limit 5 --json databaseId --jq '.[].databaseId')
against=()
for run in $runs; do
    if gh run download "$run" --name junit-linux --dir "$main_reports/$run" 2> /dev/null; then
        against+=("$main_reports/$run/junit.xml")
    else
        echo "suite-times: main's run $run kept no test times" >&2
    fi
done
harness suite-times "$junit" "${against[@]}"
