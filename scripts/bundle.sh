#!/bin/sh
# Assembles the release bundle from what `build.sh linux --bundle` built: `bundle.sh`, printing its folder.
# The bundle is laid out like a checkout that has been built, so the run scripts work in it
# unchanged: scripts/ and content/ at the root, the binaries where env.sh looks for them under
# out/ (bundle-run.sh points MORK_OUT there). A machine with a shell and a GPU driver can run it;
# it needs no toolchain.
# `provenance` is the identity the build recorded (stamp.sh) and the binaries' checksums; the
# stamps of the bundle's runs take the identity from the same file.
# A bundle offers only runs it can make: one that leaves out what a run bundle-run.sh lists needs is
# refused (bundle-check.sh).
set -eu
. "$(dirname "$0")/env.sh"

# The binaries must come from the one build that the identity names.
identity=$("$here/scripts/stamp.sh" built "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)")
# The run scripts and the content come from the checkout as it is now, and a bundle carries no
# checkout to tell a moved one by (D-APOFYGVUKEGASUON): the checkout must be the code the build
# recorded, before they are taken and after.
"$here/scripts/stamp.sh" unmoved "$identity"

mkdir -p "$out"
bundle=$(mktemp -d "$out/bundle.XXXXXX")
# A bundle that is refused, or not finished, leaves nothing to be taken for one.
made=$bundle
trap '[ -z "$made" ] || rm -rf -- "$made"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir -p "$bundle/scripts" "$bundle/out/linux" "$bundle/out/cargo/release"

# The font's licence goes with the binaries that carry the font (build.sh).
cp "$(client_binary linux)" "$(other_digest_client_binary linux)" "$(variant_dir linux)/client-window" "$(variant_dir linux)/world-test" "$(world_identity linux)" "$(client_identity linux)" \
    "$(variant_dir linux)/IntelOneMono-OFL.txt" "$bundle/out/linux/"
cp "$(server_binary linux)" "$(server_identity linux)" "$bundle/out/cargo/release/"
# Compiled here, as the target has no toolchain to compile them with: every set where content_dir
# looks, and the base set where the binaries look by default. Its report goes to stderr, since
# this script's output is the bundle's folder.
"$here/scripts/content.sh" >&2
cp -R "$content_root" "$bundle/out/content"
cp -R "$(content_dir base)" "$bundle/content"
# Unpacked here, as the target has no toolchain to unpack them with.
[ -f "$assets_dir/.unpacked" ] || { echo "bundle: no unpacked assets in $assets_dir; mise run test unpacks them" >&2; exit 1; }
cp -R "$assets_dir" "$bundle/out/assets"
for script in env.sh stamp.sh budget.sh bench.sh frames.sh frame.sh frame-unsynced.sh play.sh crowd.sh doll-close.sh pitch.sh dig.sh ui-screen.sh client-test.sh world.sh bundle-run.sh; do
    cp "$here/scripts/$script" "$bundle/scripts/"
done
# The void rule's limits, whose one home is mise.toml, as this build has them: bundle-run.sh exports
# them, so a run on a machine without mise judges by the same (budget.sh).
{
    echo "TEST_OTHERS_PERCENT=${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml}"
    echo "TEST_QUIET_WAIT_SECONDS=${TEST_QUIET_WAIT_SECONDS:?TEST_QUIET_WAIT_SECONDS is set in mise.toml}"
} > "$bundle/measure.env"

# Nor did it move while they were taken.
"$here/scripts/stamp.sh" unmoved "$identity"
# And it can make every run it offers.
"$here/scripts/bundle-check.sh" "$bundle"
{
    echo "$identity"
    cd "$bundle"
    sha256sum out/linux/client out/linux/client-other-digest out/linux/client-window out/linux/world-test out/cargo/release/mork-server
} > "$bundle/provenance"

made=""
echo "$bundle"
