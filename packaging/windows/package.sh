#!/usr/bin/env bash
# Packs the programs that `cargo build --release --locked -p letter-app` and
# packaging/translator.sh left, as a zip and as a setup program. It runs in the
# bash of Git for Windows and needs 7z.
# Usage: packaging/windows/package.sh <version> <folder for the packages>
set -euo pipefail

version=$1
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$(cd "$2" && pwd)
programs=${CARGO_TARGET_DIR:-$root/target}/release
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

folder=$work/letter-$version
mkdir "$folder"
for program in letter letter-cli letter-translator; do
    cp "$programs/$program.exe" "$folder"
done
cp "$here/README.release.txt" "$folder/README.txt"
"$root/packaging/notices.sh" "$folder/licences"
(cd "$work" && 7z a -tzip -mx=9 "$out/letter-$version-windows-x64.zip" "letter-$version")
"$here/setup.sh" "$version" "$folder" "$out"
