# shellcheck shell=bash disable=SC2034
# Sourced by the doctor and setup tasks; not a task itself (it is not executable).
# Reads prerequisites.tsv, whose format is documented in that file. The results of a check
# reach the sourcing task through the globals check_status and check_detail.

prerequisites_file="$(dirname "${BASH_SOURCE[0]}")/prerequisites.tsv"

# Calls "$@" with the four columns of every prerequisite: name, check, why, get.
# A row that is not four non-empty tab-separated fields without edge whitespace stops the
# task with exit 2, since a shifted column would silently check the wrong thing.
for_each_prerequisite() {
    local tab=$'\t' field
    field="[^[:space:]]([^$tab]*[^[:space:]])?"
    local row_pattern="^$field$tab$field$tab$field$tab$field\$"
    local line name check why get number=0
    while IFS= read -r line || [[ -n $line ]]; do
        number=$((number + 1))
        [[ -z $line || $line == '#'* ]] && continue
        if [[ ! $line =~ $row_pattern ]]; then
            echo "prerequisites.tsv line $number: want name, check, why and get, each non-empty, tab-separated, without leading or trailing spaces" >&2
            exit 2
        fi
        IFS=$tab read -r name check why get <<< "$line"
        "$@" "$name" "$check" "$why" "$get"
    done < "$prerequisites_file"
}

# Prints the first version number a command reports, from `--version` or else `version`
# (zig has only the latter). Prints nothing when the command fails or reports none.
command_version() {
    local flag output
    for flag in --version version; do
        output=$("$1" "$flag" 2>&1) || true
        if [[ $output =~ [0-9]+(\.[0-9]+)+ ]]; then
            printf '%s\n' "${BASH_REMATCH[0]}"
            return
        fi
    done
}

# Succeeds when version $1 is at least version $2.
version_at_least() {
    [[ $(printf '%s\n%s\n' "$1" "$2" | sort -V | head -n1) == "$2" ]]
}

# Sets check_status (ok, MISSING or WRONG VERSION) and check_detail for a check expression.
run_check() {
    check_status=ok
    check_detail=
    local kind=${1%%:*} spec=${1#*:}
    case $kind in
        cmd) check_command "$spec" ;;
        pc) pkg-config --exists "$spec" 2>/dev/null || check_status=MISSING ;;
        tool) mise where "$spec" >/dev/null 2>&1 || check_status=MISSING ;;
        target) check_rust_target "$spec" ;;
        file) [[ -e $spec ]] || check_status=MISSING ;;
        *) echo "prerequisites.tsv: unknown check kind '$kind'" >&2; exit 2 ;;
    esac
}

check_rust_target() {
    local installed
    installed=$(rustup target list --installed 2>/dev/null) || true
    [[ $'\n'$installed$'\n' == *$'\n'"$1"$'\n'* ]] || check_status=MISSING
}

# check_command NAME[OP VERSION]: OP is >=, == or absent.
check_command() {
    local name=$1 op='' wanted='' found
    if [[ $1 =~ ^([^=\>]+)(\>=|==)(.+)$ ]]; then
        name=${BASH_REMATCH[1]} op=${BASH_REMATCH[2]} wanted=${BASH_REMATCH[3]}
    fi
    if ! command -v "$name" > /dev/null; then
        check_status=MISSING
        return
    fi
    [[ -z $op ]] && return
    found=$(command_version "$name")
    if [[ -z $found ]]; then
        check_status=MISSING
        check_detail='on PATH but reports no version'
        return
    fi
    check_detail="found $found, need $op $wanted"
    if [[ $op == '==' && $found != "$wanted" ]] || { [[ $op == '>=' ]] && ! version_at_least "$found" "$wanted"; }; then
        check_status='WRONG VERSION'
    fi
}
