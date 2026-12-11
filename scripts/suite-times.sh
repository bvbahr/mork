#!/usr/bin/env bash
# The Rust tests' times of a suite run against main's (D-XZPKTZAKR3B25SHE):
# `suite-times.sh <junit>`, the report test.sh's rust tests step wrote, held against those of main's
# last CI runs that passed, up to five, as Markdown on stdout (`harness suite-times`), which ci.yml
# writes to its job summary and its log. The shared world's tests show against their pinned targets
# too, which test.sh holds them to on CI.
# Main's reports are the `junit-linux` artifacts ci.yml keeps; a run that kept none, as runs before
# the artifact did not, or whose artifact expired, is left out and said so in the log. Any other
# failure to read main's runs leaves them out too, and is said in the summary as well, and fails the
# script once the summary is out, so that a comparison gone dark shows. Needs gh, signed in to the
# repository's GitHub.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
[ "$#" -eq 1 ] || { echo "usage: suite-times.sh <junit>" >&2; exit 2; }
[ -s "$1" ] || { echo "suite-times: no report at $1: the rust tests did not run" >&2; exit 1; }
junit=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$here"
# gh names the repository after a remote that fetches from GitHub, which a clone that fetches from
# elsewhere and only pushes there (a pushurl) has none of: GH_REPO, when the host does not set it,
# names the first GitHub repository among the remotes' URLs, push URLs included.
if [ -z "${GH_REPO:-}" ]; then
    while read -r _ url; do
        if [[ $url =~ github\.com[:/]([^/]+/[^/]+)$ ]]; then
            export GH_REPO=${BASH_REMATCH[1]%.git}
            break
        fi
    done < <(git config --get-regexp '^remote\..*\.(push)?url$' || true)
fi
main_reports=$run_dir/main-junit
rm -rf "$main_reports"
mkdir -p "$main_reports"
against=() unread=()
# gh's complaints, kept apart from what it answers, which a warning would otherwise join.
said=$main_reports/gh-said
# Newest first, as gh lists them. A run of main this one is, still going, has not passed yet.
if ! runs=$(gh run list --workflow ci.yml --branch main --status success --limit 5 --json databaseId \
    --jq '.[].databaseId' 2>"$said"); then
    unread+=("main's runs, which gh could not list: $(<"$said")")
    runs=
fi
# Whether a run kept the artifact is asked of the API, not read from gh's wording of a failed
# download, so that only a real failure to read is said as one.
for run in $runs; do
    if ! kept=$(gh api "repos/{owner}/{repo}/actions/runs/$run/artifacts?name=junit-linux" \
        --jq '[.artifacts[] | select(.expired | not)] | length' 2>"$said"); then
        unread+=("main's run $run, whose artifacts gh could not list: $(<"$said")")
    elif [ "$kept" -eq 0 ]; then
        echo "suite-times: main's run $run kept no test times" >&2
    elif gh run download "$run" --name junit-linux --dir "$main_reports/$run" 2>"$said"; then
        against+=("$main_reports/$run/junit.xml")
    else
        unread+=("main's run $run, which gh could not download: $(<"$said")")
    fi
done
harness suite-times .config/test-targets.txt "$junit" "${against[@]}"
[ "${#unread[@]}" -gt 0 ] || exit 0
printf '\nLeft out, unread:\n\n'
for what in "${unread[@]}"; do
    printf -- '- %s\n' "$what"
    echo "suite-times: $what" >&2
done
exit 1
