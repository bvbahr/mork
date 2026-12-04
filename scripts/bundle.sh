#!/bin/sh
# Assembles the release bundle from what `build.sh linux` built: `bundle.sh`, printing its folder.
# The bundle is laid out like a checkout that has been built, so the run scripts work in it
# unchanged: scripts/ and content/ at the root, the binaries where env.sh looks for them under
# out/ (bundle-run.sh points MORK_OUT there). A machine with a shell and a GPU driver can run it;
# it needs no toolchain.
# `provenance` is the identity the build recorded (stamp.sh) and the binaries' checksums; the
# stamps of the bundle's runs take the identity from the same file.
set -eu
. "$(dirname "$0")/env.sh"

# The binaries must come from the one build that the identity names.
identity=$("$here/scripts/stamp.sh" built "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)")

mkdir -p "$out"
bundle=$(mktemp -d "$out/bundle.XXXXXX")
mkdir -p "$bundle/scripts" "$bundle/out/linux" "$bundle/out/cargo/release"

cp "$(client_binary linux)" "$(variant_dir linux)/client-window" "$(variant_dir linux)/world-test" "$(world_identity linux)" "$(client_identity linux)" "$bundle/out/linux/"
cp "$(server_binary linux)" "$(server_identity linux)" "$bundle/out/cargo/release/"
cp -R "$here/content" "$bundle/content"
# Unpacked here, as the target has no toolchain to unpack them with.
[ -f "$assets_dir/.unpacked" ] || { echo "bundle: no unpacked assets in $assets_dir; mise run test unpacks them" >&2; exit 1; }
cp -R "$assets_dir" "$bundle/out/assets"
for script in env.sh stamp.sh bench.sh frames.sh frame.sh frame-far.sh play.sh crowd.sh client-test.sh world.sh bundle-run.sh; do
    cp "$here/scripts/$script" "$bundle/scripts/"
done
cp -R "$here/scripts/test-content" "$here/scripts/test-content-skewed" "$bundle/scripts/"
# Derived here, as the target has no node to derive them with; where env.sh's content_variant finds them.
mkdir -p "$bundle/out/content-variants"
for variant in "$here"/scripts/content-variants/*.json; do
    name=$(basename "$variant" .json)
    node "$here/scripts/content-variant.mjs" "$here/content" "$variant" "$bundle/out/content-variants/$name"
done

{
    echo "$identity"
    cd "$bundle"
    sha256sum out/linux/client out/linux/client-window out/linux/world-test out/cargo/release/mork-server
} > "$bundle/provenance"

echo "$bundle"
