#!/usr/bin/env bash
# Packs the programs that `cargo build --release --locked -p letter-app` left, as
# a .tar.gz and as a .deb, with the one of packaging/translator.sh. It needs
# cargo-deb and dpkg-dev.
# Usage: packaging/linux/package.sh <version> <folder for the packages>
set -euo pipefail

version=$1
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$(realpath "$2")
programs=${CARGO_TARGET_DIR:-$root/target}/release
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

folder=$work/letter-$version
mkdir "$folder"
cp "$programs/letter" "$programs/letter-cli" "$programs/letter-translator" "$folder"
cp "$here/README.txt" "$folder"
cp "$here/md.redstone.letter.desktop" "$here/md.redstone.letter.metainfo.xml" "$folder"
cp "$root/packaging/icon.svg" "$folder/md.redstone.letter.svg"
"$root/packaging/notices.sh" "$folder/licences"
tar -C "$work" --owner=0 --group=0 -czf "$out/letter-$version-linux-x64.tar.gz" "letter-$version"

cd "$root"
cargo deb -p letter-app --no-build --locked --output "$out/letter-$version-linux-x64.deb"
