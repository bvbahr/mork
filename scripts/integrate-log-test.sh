#!/usr/bin/env bash
# Proves that integrate-log.sh reads the project log's merge records whole: the count runs from the
# last reset, the real forms count or are exceptions, and a record without its commit, CI run,
# number or review, a number out of order, another review, or a merge with neither count nor
# exception makes the history unreadable; and that a merge is completed only by its whole record
# in the Log section, not by its commit named in other words, elsewhere or in another section.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/integrate-log.sh"
work=$run_dir/integrate-log-test
failed=0
fail() { echo "integrate-log-test: $*" >&2; failed=1; }

rm -rf "$work"
mkdir -p "$work"

# log_of <name> <record>...: a project file whose Log holds the records, each dated.
log_of() {
    local file=$work/$1 record
    shift
    { printf '%s\n' '# project' '' '## Notes' '- 2026-12-01 drive: u merged 0badc0de, CI 9 (records)' '' '## Log'
        for record in "$@"; do printf '%s\n' "- 2026-12-02 $record"; done
    } > "$file"
    printf '%s\n' "$file"
}
reset='review 9: merge 0 of 3 since the review at abcdef01'
counted_one='drive: a merged 01234567, CI 5; merge 1 of 3 since the review at abcdef01'

# reads <name> <count and review wanted> <record>...
reads() {
    local name=$1 wanted=$2 got
    shift 2
    got=$(log_history "$(log_of "$name" "$@")" 2>&1) || got="unreadable: $got"
    [ "$got" = "$wanted" ] || fail "$name: read '$got', not '$wanted'"
}
# unreadable <name> <record>...
unreadable() {
    local name=$1 status=0
    shift
    log_history "$(log_of "$name" "$@")" > /dev/null 2>&1 || status=$?
    [ "$status" != 0 ] || fail "$name: an unreadable history was read"
}

reads fresh "0 abcdef01" "$reset"
reads one "1 abcdef01" "drive: old merged 11111111, CI 1; merge 3 of 3 since the review at 11111111" 'old merged, no count' "$reset" "$counted_one"
reads exceptions "1 abcdef01" "$reset" "$counted_one" \
    'drive: f merged ab9bc5bb (review-fix merge, not counted) and closed' \
    'drive: g diagnosed and merged (records, c40d15f4); held' \
    'drive: h merged 12345678, CI 7 (review-fix, not counted)' \
    'drive: i merged 22345678 (records)' \
    'a note that names no merge'
reads real-count "2 969c9675" 'review 58: merge 0 of 3 since the review at 969c9675' \
    'drive: told step 5 (demo horde) merged 8ebe72a6, CI 49805574773; merge 1 of 3 since the review at 969c9675; demo servers' \
    'drive: crowd 2b merged 9ebe72a6, CI 49805574774; merge 2 of 3 since the review at 969c9675'
reads review-report "1 22222222" "$reset" "$counted_one" \
    'review 59 (11111111..22222222): 0 Must, 1 Should; finding 1: lapsed; the count restarts here, merge 0 of 3 since the review at 22222222; findings 2-8 follow' \
    'drive: z merged 05678901, CI 8; merge 1 of 3 since the review at 22222222'
unreadable no-reset "$counted_one"
unreadable no-ci "$reset" 'drive: a merged 01234567; merge 1 of 3 since the review at abcdef01'
unreadable no-commit "$reset" 'drive: a merged, CI 5; merge 1 of 3 since the review at abcdef01'
unreadable no-merge "$reset" 'drive: a, CI 5; merge 1 of 3 since the review at abcdef01'
unreadable no-review "$reset" 'drive: a merged 01234567, CI 5; merge 1 of 3'
unreadable gap "$reset" 'drive: a merged 01234567, CI 5; merge 2 of 3 since the review at abcdef01'
unreadable repeated "$reset" "$counted_one" "$counted_one"
unreadable other-review "$reset" 'drive: a merged 01234567, CI 5; merge 1 of 3 since the review at 99999999'
unreadable uncounted-merge "$reset" 'drive: a merged 01234567, CI 5'
unreadable no-reset-at-all 'nothing'
# Only a record that opens as a review's, and is not mere prose, resets the count.
unreadable prose-reset "$reset" "$counted_one" 'note: remember merge 0 of 3 since the review at 99999999'
unreadable prose-review "$reset" "$counted_one" 'review 59 deferred; remember merge 0 of 3 since the review at 99999999'
unreadable prose-range "$reset" "$counted_one" 'review 59 (11111111..22222222): none; merge 0 of 3 since the review at 33333333'
unreadable prose-only 'some prose with merge 0 of 3 since the review at abcdef01'
# Exceptions are whole records: a commit is named, a generated form is exact.
unreadable fix-no-commit "$reset" 'drive: x merged (review-fix, not counted)'
unreadable fix-no-ci "$reset" 'drive: x merged 01234567 (review-fix, not counted)'
unreadable records-no-commit "$reset" 'drive: x merged (records)'
unreadable records-trailing "$reset" 'drive: x merged 01234567 (records) and then more'
reads legacy "0 abcdef01" "$reset" 'drive: f merged ab9bc5bb (review-fix merge, not counted) and closed' \
    'drive: g diagnosed and merged (records, c40d15f4); held'

# completed <name> <mode> <wanted yes|no> <record>...: for unit u and commit 01234567.
completed() {
    local name=$1 mode=$2 wanted=$3 got=no
    shift 3
    ! log_completed "$(log_of "$name" "$@")" "$mode" u 01234567 || got=yes
    [ "$got" = "$wanted" ] || fail "$name: completed is $got, not $wanted"
}
completed records-whole records yes 'drive: u merged 01234567 (records)'
completed records-prose records no 'drive: u merged 01234567 (records) and then some' 'see drive: u merged 01234567 (records)'
completed records-other-unit records no 'drive: v merged 01234567 (records)'
completed fix-whole review-fix yes 'drive: u merged 01234567, CI 12 (review-fix, not counted)'
completed fix-no-ci review-fix no 'drive: u merged 01234567, CI x (review-fix, not counted)' 'drive: u merged 01234567 (review-fix, not counted)'
completed counted-whole counted yes 'drive: u merged 01234567, CI 12; merge 2 of 3 since the review at abcdef01'
completed counted-no-ci counted no 'drive: u merged 01234567; merge 2 of 3 since the review at abcdef01'
completed counted-no-review counted no 'drive: u merged 01234567, CI 12; merge 2 of 3'
completed counted-other-mode counted no 'drive: u merged 01234567 (records)'
completed counted-other-commit counted no 'drive: u merged 11234567, CI 12; merge 2 of 3 since the review at abcdef01'
# The same record in the Notes section, ahead of the Log, is no completion.
printf '%s\n' '## Notes' '- 2026-12-01 drive: u merged 01234567 (records)' '## Log' > "$work/notes-only"
! log_completed "$work/notes-only" records u 01234567 || fail "notes-only: a record outside the Log completed it"

[ "$failed" = 0 ] || exit 1
echo "integrate-log-test: ok"
