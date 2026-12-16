# shellcheck shell=bash
# Sourced by integrate.sh: the project unit's log, read as records. A record is one "- <date> <text>"
# line of the `## Log` section. The merge count (AGENTS.md, Drive, `cadence`) runs from the last
# reset record; every record after it that is about a merge (it says "merged" or "merge n of 3")
# must be a whole record of one of the forms below, or the history is ambiguous and nothing is guessed.
#   reset       "review <n>: merge 0 of 3 since the review at <commit>"; or, as a review's report logs it,
#               "review <n> (<commit>..<commit>): ...; the count restarts here, merge 0 of 3 since the
#               review at <commit>", the review at the range's end
#   counted     "drive: <unit> merged <commit>, CI <run>; merge n of 3 since the review at <commit>", n one
#               more than the record before, the review the reset's
#   records     "drive: <unit> merged <commit> (records)"; legacy "drive: <unit> ... merged (records, <commit>)"
#   review fix  "drive: <unit> merged <commit>, CI <run> (review-fix, not counted)"; legacy
#               "drive: <unit> merged <commit> (review-fix merge, not counted)"
# The writer (log_line) makes the first, third and fourth forms, and log_completed holds a record to
# them whole.

log_review_every=3
log_sha='[0-9a-f]{7,40}'
log_run='[0-9]+'
log_reset_form="^review [0-9]+( \\($log_sha\\.\\.($log_sha)\\))?: (.*; the count restarts here, )?merge 0 of $log_review_every since the review at ($log_sha)([^0-9a-f]|\$)"
log_counted_form="^drive: .+ merged ($log_sha), CI ($log_run); merge ([0-9]+) of $log_review_every since the review at ($log_sha)([^0-9a-f]|\$)"
log_exception_form="^drive: .+ merged ($log_sha)( \(records\)\$|, CI $log_run \(review-fix, not counted\)\$| \(review-fix merge, not counted\)([^0-9a-f]|\$))|^drive: .+ merged \(records, $log_sha\)"

# log_records <file>: the text of each record in the Log section, after its date.
log_records() {
    local in_log=no line
    while IFS= read -r line; do
        if [ "$line" = "## Log" ]; then in_log=yes; continue; fi
        case $line in "## "*) in_log=no ;; esac
        [ "$in_log" = yes ] || continue
        [[ $line =~ ^-\ [0-9]{4}-[0-9]{2}-[0-9]{2}\ (.*)$ ]] && printf '%s\n' "${BASH_REMATCH[1]}"
    done < "$1"
    return 0
}

# log_section_of <line number>: the heading of the section of a file, read from stdin, the line is in.
log_section_of() {
    local section="" line count=0
    while IFS= read -r line; do
        count=$((count + 1))
        case $line in "## "*) section=$line ;; esac
        [ "$count" -lt "$1" ] || { printf '%s\n' "$section"; return 0; }
    done
    return 1
}

# log_history <file>: "<counted merges> <review commit>" since the last reset; fails, saying why on
# stderr, when the history is not readable.
log_history() {
    local line review="" counted=0 number since=()
    while IFS= read -r line; do
        if [[ $line =~ $log_reset_form ]] && { [ -z "${BASH_REMATCH[2]}" ] || [ "${BASH_REMATCH[2]}" = "${BASH_REMATCH[4]}" ]; }; then
            review=${BASH_REMATCH[4]} since=()
        else
            since+=("$line")
        fi
    done < <(log_records "$1")
    [ -n "$review" ] || { echo "the log has no 'review <n> ... merge 0 of $log_review_every since the review at <commit>' reset record" >&2; return 1; }
    for line in "${since[@]}"; do
        if [[ $line =~ $log_counted_form ]]; then
            number=${BASH_REMATCH[3]}
            { [[ ${BASH_REMATCH[4]} == "$review"* ]] || [[ $review == "${BASH_REMATCH[4]}"* ]]; } \
                || { echo "a count record names another review than $review: $line" >&2; return 1; }
            [ "$number" -eq $((counted + 1)) ] || { echo "merge $number follows $counted counted: $line" >&2; return 1; }
            counted=$number
        elif [[ $line == *merged* || $line =~ merge\ [0-9]+\ of\ $log_review_every ]] && ! [[ $line =~ $log_exception_form ]]; then
            echo "a merge record is no whole counted, records or review-fix record: $line" >&2
            return 1
        fi
    done
    printf '%s %s\n' "$counted" "$review"
}

# log_line <mode> <unit> <commit> <CI run> <n> <review>: the record a merge of that mode is logged as.
log_line() {
    case $1 in
        records) printf 'drive: %s merged %s (records)' "$2" "$3" ;;
        review-fix) printf 'drive: %s merged %s, CI %s (review-fix, not counted)' "$2" "$3" "$4" ;;
        counted) printf 'drive: %s merged %s, CI %s; merge %s of %s since the review at %s' "$2" "$3" "$4" "$5" "$log_review_every" "$6" ;;
    esac
}

# log_completes <record> <mode> <unit> <commit>: whether the record is, whole, what a merge of that
# mode logs.
log_completes() {
    local record=$1 mode=$2 prefix="drive: $3 merged $4" rest
    case $mode in
        records) [ "$record" = "$prefix (records)" ] ;;
        review-fix)
            rest=${record#"$prefix, CI "}
            [[ $record == "$prefix, CI "* && $rest =~ ^$log_run\ \(review-fix,\ not\ counted\)$ ]]
            ;;
        counted)
            rest=${record#"$prefix, CI "}
            [[ $record == "$prefix, CI "* && $rest =~ ^$log_run\;\ merge\ [1-9]\ of\ $log_review_every\ since\ the\ review\ at\ $log_sha$ ]]
            ;;
    esac
}

# log_completed <file> <mode> <unit> <commit>: whether a record in the file's Log completes the merge.
log_completed() {
    local line
    while IFS= read -r line; do
        ! log_completes "$line" "$2" "$3" "$4" || return 0
    done < <(log_records "$1")
    return 1
}
