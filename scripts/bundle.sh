#!/usr/bin/env bash
# Assembles the release bundle from what `build.sh linux --bundle` built: `bundle.sh <identity> [<set>]`,
# printing its folder. <set> is the content the bundle's binaries read when they are given none, base
# unless named. <identity> is the one the caller's build handed it (build.sh's identity file):
# a bundle is of the build its caller made, and a build of other code that ran since is refused
# (build_lock, env.sh).
# The bundle is laid out like a checkout that has been built, so the run scripts work in it
# unchanged: scripts/ and content/ at the root, the binaries where env.sh looks for them under
# out/ (bundle-run.sh points MORK_OUT there). A machine with a shell and a GPU driver can run it;
# it needs no toolchain.
# `provenance` is the identity the build recorded (`harness stamp`), the content tree the bundle's
# content was compiled from (`content`: shipped, or the name of a measured view, as the caller selected
# it, env.sh's select_content_tree) and the binaries' checksums; the stamps of the bundle's runs take the
# identity from the same file. The tree is the caller's explicit choice: deploy.sh selects the measured
# view for the reference machine's runs, and any other bundle is of the shipped tree (bundle-run.sh
# refuses a run that measures there from a bundle of the shipped one).
# A bundle offers only runs it can make: it ships every script and every file the linux build made,
# as a built checkout holds them, not a list kept per run (D-PWALBU6IOERJVPIA).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
[ $# -eq 1 ] || [ $# -eq 2 ] || { echo "usage: bundle.sh <identity> [<set>]" >&2; exit 2; }
expected=$1
content_set=${2:-base}

# No build of the checkout changes what is read here while it is read (build_lock, env.sh).
build_lock_take bundle
# The binaries must come from the one build that the identity names, and that build must be of the
# caller's code: a build of the same code since is as good as the caller's.
identity=$(harness stamp built "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)")
if [ "$identity" != "$expected" ]; then
    echo "bundle: the build is $(printf '%s\n' "$identity" | harness stamp part - name), not" \
        "$(printf '%s\n' "$expected" | harness stamp part - name), the build this bundle is of: another build" \
        "ran since; build again" >&2
    exit 1
fi
# The run scripts and the content come from the checkout as it is now, and a bundle carries no
# checkout to tell a moved one by (D-APOFYGVUKEGASUON): the checkout must be the code the build
# recorded, before they are taken and after.
harness stamp unmoved "$identity"

mkdir -p "$out"
bundle=$(mktemp -d "$out/bundle.XXXXXX")
# A bundle that is refused, or not finished, leaves nothing to be taken for one.
made=$bundle
trap '[ -z "$made" ] || rm -rf -- "$made"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir -p "$bundle/scripts" "$bundle/tools/harness" "$bundle/out/linux" "$bundle/out/cargo/release"

# Every file the linux build made, which build.sh leaves alone at the top of its folder: the
# programs, the harness among them, their identities and the font's licence, which goes with the
# binaries that carry the font.
find "$(variant_dir linux)" -maxdepth 1 -type f -exec cp -t "$bundle/out/linux/" {} +
cp "$(server_binary linux)" "$(server_identity linux)" "$bundle/out/cargo/release/"
# Compiled here, as the target has no toolchain to compile them with: every set where content_dir
# looks, and the chosen set where the binaries look by default. Its report goes to stderr, since
# this script's output is the bundle's folder.
"$here/scripts/content.sh" >&2
# Never ship a private or outside content folder through a path escape or symlink.
set_dir=$(content_dir "$content_set")
real_content_root=$(realpath -e -- "$content_root")
real_set_dir=$(realpath -e -- "$set_dir")
case "$real_set_dir" in
    "$real_content_root"/*) ;;
    *)
        echo "bundle: content set '$content_set' resolves outside $content_root" >&2
        exit 2
        ;;
esac
cp -R "$content_root" "$bundle/out/content"
cp -R "$real_set_dir" "$bundle/content"
# Unpacked here, as the target has no toolchain to unpack them with; its report goes to stderr too.
assets_unpack >&2
cp -R "$assets_dir" "$bundle/out/assets"
cp "$here"/scripts/*.sh "$bundle/scripts/"
# The trials' budgets and rungs, where the harness reads them under the folder it runs in (trial.sh).
cp "$here/tools/harness/trials.json" "$bundle/tools/harness/"
# The void rule's limits, whose one home is mise.toml, as this build has them: bundle-run.sh exports
# them, so a run on a machine without mise judges by the same (budget.sh).
{
    echo "TEST_OTHERS_PERCENT=${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml}"
    echo "TEST_QUIET_WAIT_SECONDS=${TEST_QUIET_WAIT_SECONDS:?TEST_QUIET_WAIT_SECONDS is set in mise.toml}"
} > "$bundle/measure.env"

# Nor did it move while they were taken.
harness stamp unmoved "$identity"
{
    echo "$identity"
    echo "content $content_tree"
    cd "$bundle"
    sha256sum out/linux/* out/cargo/release/*
} > "$bundle/provenance"

made=""
echo "$bundle"
