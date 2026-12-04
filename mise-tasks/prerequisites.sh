# shellcheck shell=bash disable=SC2034
# Sourced by the doctor and setup tasks; not a task itself (it is not executable).
# Reads prerequisites.tsv, whose format is documented in that file. The results of a check
# reach the sourcing task through the globals check_status and check_detail.

prerequisites_file="$(dirname "${BASH_SOURCE[0]}")/prerequisites.tsv"

# Calls "$@" with the four columns of every prerequisite: name, check, why, get.
for_each_prerequisite() {
    local name check why get
    while IFS=$'\t' read -r name check why get; do
        [[ -z $name || $name == '#'* ]] && continue
        "$@" "$name" "$check" "$why" "$get"
    done < "$prerequisites_file"
}

# Prints the first version number a command reports, from `--version` or else `version`
# (zig has only the latter). Prints nothing when the command fails or reports none.
command_version() {
    local flag version
    for flag in --version version; do
        version=$("$1" "$flag" 2>&1 | grep -Eom1 '[0-9]+(\.[0-9]+)+') && [[ -n $version ]] && {
            printf '%s\n' "$version"
            return
        }
    done
    return 0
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
        target) rustup target list --installed 2>/dev/null | grep -qx "$spec" || check_status=MISSING ;;
        file) [[ -e $spec ]] || check_status=MISSING ;;
        *) echo "prerequisites.tsv: unknown check kind '$kind'" >&2; exit 2 ;;
    esac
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
