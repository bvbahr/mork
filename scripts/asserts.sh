# shellcheck shell=bash disable=SC2034,SC2154
# Sourced by private-content-test.sh and pre-push-test.sh: what their cases assert with. The sourcer sets $work,
# puts what a case's command said on stderr in $work/stderr and its exit status in $status, and ends with $failed.

# work and status are the sourcer's, and failed is read by it.
fail() {
    echo "$(basename "$0" .sh): $*" >&2
    failed=1
}

assert_status() {
    local want=$1 label=$2
    if [ "$status" -ne "$want" ]; then
        fail "$label: exited $status, want $want (stderr: $(cat "$work/stderr"))"
    fi
}

assert_stderr_has() {
    local needle=$1 label=$2
    if ! grep -Fq -- "$needle" "$work/stderr"; then
        fail "$label: stderr missing '$needle' (got: $(cat "$work/stderr"))"
    fi
}

assert_stderr_lacks() {
    local needle=$1 label=$2
    if grep -Fq -- "$needle" "$work/stderr"; then
        fail "$label: stderr leaked '$needle' (got: $(cat "$work/stderr"))"
    fi
}
