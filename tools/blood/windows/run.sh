#!/usr/bin/env bash
# Builds and runs three small Blood programs, which answer whether mork's port can ship on Windows:
# one without C, one with C compiled in against SDL3, and one with C++ (Luau) behind mork's thin C.
#
#   run.sh <work folder>
#
# On Windows (Git Bash, with Visual Studio's C++ build tools and the Windows SDK installed) it
# fetches Blood, LLVM and SDL3 into the work folder. Elsewhere it takes BLOOD and BLOOD_CC from the
# environment and the system's SDL3, which tries the programs out before Windows does.
set -euo pipefail
shopt -s inherit_errexit

blood_version=0.0.28
blood_sha256=096ab95093b94792736121437f43f5eed7a240d14030196c126db79dd1f6aa0b
# Blood wants clang 16 or newer, and clang 24 has crashed on its output.
llvm_version=23.1.7
llvm_sha256=525654af41500b4ead89a02f1657d23fc1351ffb3950a936155fd19bf77c5322
sdl_version=3.4.22
sdl_sha256=8e2abf2c6a0d91593b1cc9af6da5368f916da7fc8defae1bb1921247ba30954b

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
mkdir -p "${1:?usage: run.sh <work folder>}"
work=$(cd "$1" && pwd)

# Never a condition of `if`, `||` or `&&`: that switches set -e off inside the step, which would then
# go on past a failure, a wrong download included, and end with its echo's success.
step() {
    local name=$1 start=$SECONDS
    shift
    echo "== $name"
    "$@"
    echo "== $name: $((SECONDS - start)) s"
}

# fetch <url> <sha256> <file>
fetch() {
    [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
    echo "$2 *$3" | sha256sum -c -
}

# unpack <archive> <folder> [member...]: Git Bash has no unzip, and Windows' own tar reads zip.
unpack() {
    local archive=$1 into=$2
    shift 2
    mkdir -p "$into"
    [ "$archive" = - ] || archive=$(cygpath -w "$archive")
    "$SYSTEMROOT/System32/tar.exe" -xf "$archive" -C "$(cygpath -w "$into")" "$@"
}

windows_tools() {
    local tools=$work/tools llvm=clang+llvm-$llvm_version-x86_64-pc-windows-msvc
    mkdir -p "$tools"
    fetch "https://github.com/anomalyco/blood/releases/download/v$blood_version/blood-$blood_version-windows-x86_64.zip" \
        "$blood_sha256" "$tools/blood.zip"
    unpack "$tools/blood.zip" "$tools/blood"
    fetch "https://github.com/llvm/llvm-project/releases/download/llvmorg-$llvm_version/$llvm.tar.zst" \
        "$llvm_sha256" "$tools/llvm.tar.zst"
    # The whole toolchain is several GB. It is packed with a 1 GiB window, which zstd reads only when told.
    zstd -dc --long=30 "$tools/llvm.tar.zst" | unpack - "$tools" \
        "$llvm/bin/clang.exe" "$llvm/bin/lld-link.exe" "$llvm/bin/llvm-ar.exe" "$llvm/bin/llvm-readobj.exe" \
        "$llvm/lib/clang/*"
    fetch "https://github.com/libsdl-org/SDL/releases/download/release-$sdl_version/SDL3-devel-$sdl_version-VC.zip" \
        "$sdl_sha256" "$tools/sdl.zip"
    unpack "$tools/sdl.zip" "$tools"
    blood=$tools/blood/bin/blood.exe
    clang=$tools/$llvm/bin/clang.exe
    ar=$tools/$llvm/bin/llvm-ar.exe
    readobj=$tools/$llvm/bin/llvm-readobj.exe
    sdl=$tools/SDL3-$sdl_version
    BLOOD_CC=$(cygpath -w "$clang")
    export BLOOD_CC
}

# The pinned Luau, compiled apart with its own flags as the client builds it (scripts/build.sh).
luau() {
    local url commit source=$work/luau objects=$work/luau-objects out=$work/src/luau/vendor
    read -r url commit <<< "$(tr -d '\r' < "$root/client/deps.pin" | awk '$1 == "luau" { print $2, $3 }')"
    if [ ! -d "$source" ]; then
        git init -q "$source"
        git -C "$source" fetch -q --depth 1 "$url" "$commit"
        git -C "$source" checkout -q --detach FETCH_HEAD
    fi
    mkdir -p "$objects" "$out/include" "$out/lib"
    cp "$source"/VM/include/*.h "$source"/Compiler/include/*.h "$root/client/src/luau_env.h" "$out/include/"
    cp "$root/client/src/luau_env.c" "$out/"
    local folder includes=()
    for folder in Common Ast Bytecode Compiler VM; do includes+=("-I$source/$folder/include"); done
    # Blood links Windows programs against the C runtime's DLL, so the C++ has to as well.
    local crt=()
    [ "$windows" = no ] || crt=(-fms-runtime-lib=dll)
    printf '%s\n' "$source"/{Common,Ast,Bytecode,Compiler,VM}/src/*.cpp |
        OBJECTS=$objects xargs -P 4 -I{} sh -c \
            'src=$1; shift; "$@" -c "$src" -o "$OBJECTS/$(basename "$src" .cpp).o"' sh {} \
            "$clang" --driver-mode=g++ -std=c++17 -w -O2 "${crt[@]}" \
            -include "$root/client/vendor/luau_config.h" "${includes[@]}" "-I$source/VM/src"
    if [ "$windows" = yes ]; then
        "$ar" rcs "$out/lib/luau.lib" "$objects"/*.o
    else
        "$ar" rcs "$out/lib/libluau.a" "$objects"/*.o
    fi
}

# program <name>: builds probe_<name> and runs it in its own folder.
program() {
    local name=$1 exe=probe_$1
    [ "$windows" = no ] || exe=$exe.exe
    cd "$work/src/$name"
    # A database is bound to one package.
    BLOOD_DB=$work/db-$name
    [ "$windows" = no ] || BLOOD_DB=$(cygpath -w "$BLOOD_DB")
    export BLOOD_DB
    step "build $name" "$blood" build "probe_$name.main" -o "$exe"
    if [ "$windows" = yes ]; then
        [ "$name" != sdl ] || cp "$sdl/lib/x64/SDL3.dll" .
        echo "$exe imports: $("$readobj" --coff-imports "$exe" | tr -d '\r' | awk '$1 == "Name:" { print $2 }' | sort -u | tr '\n' ' ')"
    fi
    local status=0 start=$SECONDS
    echo "== run $name"
    timeout 2m "./$exe" || status=$?
    echo "== run $name: $((SECONDS - start)) s"
    if [ "$status" -eq 0 ]; then
        echo "RESULT $name: works"
    else
        echo "RESULT $name: FAILED with status $status"
        failed=1
    fi
    cd "$work"
}

mkdir -p "$work/src"
for name in plain sdl luau; do
    mkdir -p "$work/src/$name"
    cp "$here/$name"/* "$work/src/$name/"
done

case $(uname -s) in
    MINGW* | MSYS*)
        windows=yes
        step "fetch tools" windows_tools
        mkdir -p "$work/src/sdl/vendor/lib" "$work/src/sdl/vendor/include"
        cp -R "$sdl/include/SDL3" "$work/src/sdl/vendor/include/"
        cp "$sdl/lib/x64/SDL3.lib" "$work/src/sdl/vendor/lib/"
        ;;
    *)
        windows=no
        blood=${BLOOD:?the blood to use} clang=${BLOOD_CC:?the clang to use} ar=${AR:-ar}
        ;;
esac
# What players have is any 64-bit x86; Blood's default asks for AVX2.
export BLOOD_CPU=generic

"$blood" --version
"$clang" --version

failed=0
program plain
program sdl
step "build Luau" luau
program luau
exit "$failed"
