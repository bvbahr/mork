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

mkdir -p "$out"
bundle=$(mktemp -d "$out/bundle.XXXXXX")
mkdir -p "$bundle/scripts" "$bundle/out/linux" "$bundle/out/cargo/release"

cp "$(client_binary linux)" "$(variant_dir linux)/client-window" "$(variant_dir linux)/identity" "$bundle/out/linux/"
cp "$(server_binary linux)" "$bundle/out/cargo/release/"
cp -R "$here/content" "$bundle/content"
for script in env.sh stamp.sh bench.sh play.sh client-test.sh bundle-run.sh; do
    cp "$here/scripts/$script" "$bundle/scripts/"
done
cp -R "$here/scripts/test-content" "$bundle/scripts/test-content"

{
    cat "$bundle/out/linux/identity"
    cd "$bundle"
    sha256sum out/linux/client out/linux/client-window out/cargo/release/mork-server
} > "$bundle/provenance"

echo "$bundle"
