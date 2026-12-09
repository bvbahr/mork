#!/usr/bin/env bash
# The shots a CI run kept, fetched into a folder for a unit's evidence: `ci-shots.sh <run id> <folder>`.
# ci.yml keeps each job's shots, for as long as it says, as an artifact named shots-<job>, laid out
# as in the job's run folder; each lands in a folder of that name inside <folder>, which must be
# new or empty so that every shot in it is the run's. Needs gh, signed in to the repository's GitHub.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
[ "$#" -eq 2 ] || { echo "usage: ci-shots.sh <run id> <folder>" >&2; exit 2; }
run=$1
mkdir -p "$2"
folder=$(cd "$2" && pwd)
[ -z "$(ls -A "$folder")" ] || { echo "ci-shots: $folder is not empty" >&2; exit 2; }
# gh names the repository after the checkout's remote.
cd "$here"
gh run download "$run" --pattern 'shots-*' --dir "$folder"
echo "$(find "$folder" -name '*.png' | wc -l) shots of run $run in $folder"
