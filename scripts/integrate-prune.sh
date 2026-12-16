# shellcheck shell=bash disable=SC2154 # the variables are integrate.sh's
# Sourced by integrate.sh: pruning the integrated branch. Nothing is deleted unless the branch's
# recorded tip is proved integrated, and what is kept is reported. integrate.sh's variables used:
# repository, branch, integration, tip (the recorded one), kept (the report's lines). The tips, the
# proof and the worktrees' judgement are the harness's (`harness integrate tips`, `integrated`,
# `worktrees`); this only runs the removals in a line.

# prune_branch: with the tip unmoved since the first run, and proved integrated, removes the branch's
# agent worktrees, then the branch locally and on origin, each only at the recorded tip.
prune_branch() {
    local stuck=no verdict text refs where ref_tip plan=$state/worktrees removable=()
    # The refs at the recorded tip, `local <tip>` and `remote <tip>`; none when the branch is gone.
    refs=$(harness integrate tips "$branch" "$tip")
    if [ -z "$refs" ]; then
        echo "integrate: $branch is pruned already"
        return 0
    fi
    if ! harness integrate integrated "$integration" "$tip"; then
        kept+=("branch $branch at $tip: not proved integrated (its merge with $integration^ is not $integration's tree)")
        return 0
    fi
    # The plan is NUL-separated pairs: `remove` and a path, or `keep` and what to report.
    harness integrate worktrees "$repository" "$branch" > "$plan"
    while IFS= read -r -d '' verdict && IFS= read -r -d '' text; do
        case $verdict in
            remove) removable+=("$text") ;;
            keep) kept+=("$text") stuck=yes ;;
        esac
    done < "$plan"
    [ "$stuck" = no ] || return 0
    for text in "${removable[@]}"; do
        git worktree remove -- "$text"
    done
    while read -r where ref_tip; do
        case $where in
            local) git update-ref -d "refs/heads/$branch" "$ref_tip" ;;
            remote) git push --quiet --delete --force-with-lease="refs/heads/$branch:$ref_tip" origin "refs/heads/$branch" ;;
        esac
    done <<< "$refs"
    echo "integrate: pruned $branch at $tip"
}
