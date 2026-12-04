#!/bin/sh
# Assembles the release bundle from what `build.sh linux` built: `bundle.sh`, printing its folder.
# The bundle is laid out like a checkout that has been built, so the run scripts work in it
# unchanged: scripts/ and content/ at the root, the binaries where env.sh looks for them under
# out/ (the run scripts get MORK_OUT=<bundle>/out). A machine with a shell and a GPU driver can run
# it; it needs no toolchain.
set -eu
. "$(dirname "$0")/env.sh"

bundle=$out/bundle
rm -rf "$bundle"
mkdir -p "$bundle/scripts" "$bundle/out/linux" "$bundle/out/cargo/release"

cp "$(client_binary linux)" "$(variant_dir linux)/client-window" "$bundle/out/linux/"
cp "$(server_binary linux)" "$bundle/out/cargo/release/"
cp -R "$here/content" "$bundle/content"
for script in env.sh bench.sh play.sh client-test.sh bundle-run.sh; do
    cp "$here/scripts/$script" "$bundle/scripts/"
done
cp -R "$here/scripts/test-content" "$bundle/scripts/test-content"

echo "$bundle"
