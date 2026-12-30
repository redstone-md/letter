#!/usr/bin/env bash
# Builds letter-windows-x64.zip on Linux. It needs the Rust target
# x86_64-pc-windows-gnu, mingw-w64, binutils, nasm, wine (64 bit), curl, unzip and zip.
# Usage: packaging/windows/build.sh [folder for the zip]
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$(realpath "${1:-$root/target}")
target=${CARGO_TARGET_DIR:-$root/target}
triple=x86_64-pc-windows-gnu
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cd "$root"

# Microsoft's shader compiler, as .NET ships it. That of wine is another one.
runtime=microsoft.windowsdesktop.app.runtime.win-x64
version=10.0.1
curl -fsSL -o "$work/runtime.zip" \
    "https://api.nuget.org/v3-flatcontainer/$runtime/$version/$runtime.$version.nupkg"
unzip -p "$work/runtime.zip" runtimes/win-x64/native/D3DCompiler_47_cor3.dll >"$work/d3dcompiler_47.dll"
echo "a05d04a270f68c8c6d6ea2d23bebf8cd1d5453b26b5442fa54965f90f1c62082  $work/d3dcompiler_47.dll" |
    sha256sum --check --quiet

renderer=$(cargo metadata --format-version 1 --locked --filter-platform "$triple" |
    python3 -c 'import json, sys
packages = json.load(sys.stdin)["packages"]
print(next(p["manifest_path"] for p in packages if p["name"] == "gpui_renderer_d3d11"))')
cp "$(dirname "$renderer")/src/shaders.hlsl" "$work"
x86_64-w64-mingw32-gcc -O1 "$here/shaders.c" -o "$work/shaders.exe" -ld3dcompiler_47
(
    # The wine of Debian and Ubuntu fails when TMPDIR is set.
    unset TMPDIR
    export WINEDEBUG=-all WINEPREFIX="$work/prefix" WINEDLLOVERRIDES="d3dcompiler_47=n;mscoree,mshtml="
    cd "$work"
    wine shaders.exe
    wineserver -w
)

# A path that stays the same, or cargo would build the renderer every time.
shaders=$target/shaders
mkdir -p "$shaders"
cp "$work"/*.cso "$shaders"
# Panics name source files; nobody has to know where this machine keeps them.
registry=${CARGO_HOME:-$HOME/.cargo}
# Of two prefixes that fit the last one counts, and the target may lie in the
# root.
remap="--remap-path-prefix=$registry=cargo --remap-path-prefix=$root=letter"
export RUSTFLAGS="${RUSTFLAGS:-} $remap --remap-path-prefix=$target=target"
GPUI_SHADERS_DIR=$shaders cargo build --release --locked --target "$triple" -p letter-app

mkdir "$work/letter"
cp "$target/$triple/release/letter.exe" "$target/$triple/release/letter-cli.exe" "$work/letter"
for program in "$work/letter"/*.exe; do
    # C code and build scripts can name a folder too, so the result is checked.
    if strings -n 6 "$program" | grep -F -e "$target" -e "$root" -e "$HOME/" -e /tmp/; then
        echo "$(basename "$program") names folders of this machine" >&2
        exit 1
    fi
done
cp "$here/README.txt" "$work/letter/README.txt"
# Whoever made a part of Letter asks that the notice goes with every copy. The
# settings show the same files.
notices=$work/letter/licences
app=$root/crates/letter-app/assets
mkdir "$notices"
cp "$root/LICENSE" "$notices/letter.txt"
cp "$root/crates/letter-attention/tools/second_opinion/LICENSES.md" "$notices/small-reader.txt"
cp "$app/fonts/OFL.txt" "$notices/onest-font.txt"
cp "$app/icons/LICENSE" "$notices/lucide-icons.txt"
cp "$app/licences/libraries.txt" "$app/licences/compilers.txt" "$notices"
(cd "$work" && rm -f "$out/letter-windows-x64.zip" && zip -qr9 "$out/letter-windows-x64.zip" letter)
(cd "$out" && sha256sum letter-windows-x64.zip | tee letter-windows-x64.zip.sha256)
