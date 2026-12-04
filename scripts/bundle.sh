#!/bin/sh
# Assembles the release bundle from what `build.sh linux` built: `bundle.sh`, printing its folder.
# The bundle is laid out like a checkout that has been built, so the run scripts work in it
# unchanged: scripts/ and content/ at the root, the binaries where env.sh looks for them under
# out/ (bundle-run.sh points MORK_OUT there). A machine with a shell and a GPU driver can run it;
# it needs no toolchain.
# `provenance` records what the bundle is made of: the commit, a hash of the uncommitted changes
# when the tree is dirty, a name that tells runs apart, and the binaries' checksums. Run it right
# after the build, so the commit it records is the one that was built.
set -eu
. "$(dirname "$0")/env.sh"

mkdir -p "$out"
bundle=$(mktemp -d "$out/bundle.XXXXXX")
mkdir -p "$bundle/scripts" "$bundle/out/linux" "$bundle/out/cargo/release"

cp "$(client_binary linux)" "$(variant_dir linux)/client-window" "$(variant_dir linux)/world-test" "$bundle/out/linux/"
cp "$(server_binary linux)" "$bundle/out/cargo/release/"
cp -R "$here/content" "$bundle/content"
for script in env.sh bench.sh play.sh client-test.sh world.sh bundle-run.sh; do
    cp "$here/scripts/$script" "$bundle/scripts/"
done
cp -R "$here/scripts/test-content" "$bundle/scripts/test-content"

# The uncommitted changes, tracked and untracked, as one hash.
changes_hash() {
    {
        git -C "$here" diff HEAD
        git -C "$here" ls-files --others --exclude-standard -z | (cd "$here" && xargs -0 -r sha256sum)
    } | sha256sum | cut -d' ' -f1
}

commit=$(git -C "$here" rev-parse HEAD)
name=$(printf %s "$commit" | cut -c1-10)
changes=clean
if [ -n "$(git -C "$here" status --porcelain)" ]; then
    changes=$(changes_hash)
    name=$name-$(printf %s "$changes" | cut -c1-8)
fi
{
    echo "commit $commit"
    echo "changes $changes"
    echo "name $name"
    cd "$bundle"
    sha256sum out/linux/client out/linux/client-window out/linux/world-test out/cargo/release/mork-server
} > "$bundle/provenance"

echo "$bundle"
