#!/usr/bin/env bash
# Makes Letter.app and a disk image of the programs that
# `cargo build --release --locked -p letter-app` left. It needs macOS and
# cargo-bundle.
# Usage: packaging/macos/package.sh <version> <arm64 or x64> <folder for the image>
set -euo pipefail

version=$1
processor=$2
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$(cd "$3" && pwd)
programs=${CARGO_TARGET_DIR:-$root/target}/release
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

(cd "$root/crates/letter-app" &&
    cargo bundle --release --bin letter --format osx --binary-path "$programs/letter")
app=$work/Letter/Letter.app
mkdir "$work/Letter"
cp -R "$programs/bundle/osx/Letter.app" "$app"
# cargo-bundle takes one program, and signs only with a certificate.
cp "$programs/letter-cli" "$app/Contents/MacOS"
"$root/packaging/notices.sh" "$app/Contents/Resources/licences"
plutil -lint "$app/Contents/Info.plist"
# "-" is the signature without a name. Apple silicon starts nothing unsigned.
codesign --force --sign - --identifier md.redstone.letter.cli "$app/Contents/MacOS/letter-cli"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"

cp "$here/README.txt" "$work/Letter"
cp -R "$app/Contents/Resources/licences" "$work/Letter/licences"
ln -s /Applications "$work/Letter/Applications"
image=$out/letter-$version-macos-$processor.dmg
# The indexer of the system sometimes holds the new volume for a moment.
for wait in 5 15 30 0; do
    hdiutil create -volname Letter -srcfolder "$work/Letter" -fs HFS+ -format UDZO -ov "$image" && break
    [ "$wait" != 0 ] || exit 1
    sleep "$wait"
done
hdiutil verify "$image"
