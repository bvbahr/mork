# shellcheck shell=bash disable=SC2154 # the variables are integrate.sh's
# Sourced by integrate.sh: pruning the integrated branch. Nothing is deleted unless the branch's
# recorded tip is proved integrated, and what is kept is reported. integrate.sh's variables used:
# repository, branch, integration, tip (the recorded one), kept (the report's lines).

# read_tips: sets local_tip and remote_tip, empty for a ref that is not there; fails when git cannot say.
read_tips() {
    local_tip=$(git rev-parse -q --verify "refs/heads/$branch" || true)
    remote_tip=$(git ls-remote --heads origin "refs/heads/$branch") || return 1
    remote_tip=${remote_tip%%$'\t'*}
}

# tips_unmoved: whether each tip that is there is the recorded one.
tips_unmoved() {
    [ -z "$local_tip" ] || [ "$local_tip" = "$tip" ] || return 1
    [ -z "$remote_tip" ] || [ "$remote_tip" = "$tip" ] || return 1
}

# integrated <tip>: whether the integration commit holds exactly the tip's changes: the tip is its
# ancestor, or merging the tip into the integration commit's parent gives, cleanly, the integration
# commit's own tree (a squash). A conflict, a failed merge or any difference in the tree is no proof.
integrated() {
    local merged
    git merge-base --is-ancestor "$1" "$integration" && return 0
    merged=$(git merge-tree --write-tree "$integration^" "$1" 2> /dev/null) || return 1
    [ "${merged%%$'\n'*}" = "$(git rev-parse "$integration^{tree}")" ]
}

# branch_worktrees: sets the arrays wt_paths and wt_locked (yes or no) to the worktrees that have the branch
# out; fails when git's listing does. The listing is NUL-separated, a path may hold anything but a
# NUL, and each record is read once, at the empty field that ends it.
branch_worktrees() {
    local listing=$state/worktrees field path="" ref="" locked=no
    wt_paths=() wt_locked=()
    git worktree list --porcelain -z > "$listing"
    while IFS= read -r -d '' field; do
        case $field in
            "worktree "*) path=${field#worktree } ref="" locked=no ;;
            "branch "*) ref=${field#branch } ;;
            locked*) locked=yes ;;
            "")
                if [ "$ref" = "refs/heads/$branch" ]; then
                    wt_paths+=("$path") wt_locked+=("$locked")
                fi
                path="" ref="" locked=no
                ;;
        esac
    done < "$listing"
}

# removable_worktree <locked> <path>: an agent's worktree, a direct child named agent-* of the repository's
# .claude/worktrees, clean and unlocked; says why when it is not.
removable_worktree() {
    local locked=$1 path=$2 under=$repository/.claude/worktrees/
    if [[ $path != "$under"agent-* || ${path#"$under"} == */* ]]; then
        kept+=("worktree $path: not an agent's worktree")
        return 1
    fi
    [ "$locked" = no ] || { kept+=("worktree $path: locked"); return 1; }
    [ -z "$(git -C "$path" status --porcelain --untracked-files=all 2> /dev/null || echo unreadable)" ] \
        || { kept+=("worktree $path: not clean"); return 1; }
}

# prune_branch: with the tip unmoved since the first run, and proved integrated, removes the branch's
# agent worktrees, then the branch locally and on origin, each only at the recorded tip.
prune_branch() {
    local at stuck=no
    read_tips || die "origin's refs cannot be read"
    if [ -z "$local_tip$remote_tip" ]; then
        echo "integrate: $branch is pruned already"
        return 0
    fi
    tips_unmoved || die "$branch's tip moved since the first run, from $tip to local ${local_tip:-none}, remote ${remote_tip:-none}: nothing is pruned"
    if ! integrated "$tip"; then
        kept+=("branch $branch at $tip: not proved integrated (its merge with $integration^ is not $integration's tree)")
        return 0
    fi
    branch_worktrees
    for at in "${!wt_paths[@]}"; do
        removable_worktree "${wt_locked[at]}" "${wt_paths[at]}" || stuck=yes
    done
    [ "$stuck" = no ] || return 0
    for at in "${!wt_paths[@]}"; do
        git worktree remove -- "${wt_paths[at]}"
    done
    if [ -n "$local_tip" ]; then
        git update-ref -d "refs/heads/$branch" "$tip"
    fi
    if [ -n "$remote_tip" ]; then
        git push --quiet --delete --force-with-lease="refs/heads/$branch:$tip" origin "refs/heads/$branch"
    fi
    echo "integrate: pruned $branch at $tip"
}
