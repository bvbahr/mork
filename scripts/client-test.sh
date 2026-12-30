#!/usr/bin/env bash
# The headless client's visits to a real server for a variant: `client-test.sh [linux|asan|windows]`
# (`harness run client-test`). A script, as ui-test.sh and unit-test.sh are, so that the suite can run
# it beside its other steps (budget.sh's steps_at_once). Windows runs under wine.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
harness run client-test "${1:-linux}"
