#!/usr/bin/env bash
# Makes Letter.app and a disk image of the programs that
# `cargo build --release --locked -p letter-app` left, with the one of
# packaging/translator.sh when it is there. It needs macOS,
# cargo-bundle and Python 3.10 or newer.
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
app=$work/Letter.app
cp -R "$programs/bundle/osx/Letter.app" "$app"
# cargo-bundle takes one program, and signs only with a certificate.
others=(letter-cli)
[ ! -f "$programs/letter-translator" ] || others+=(letter-translator)
for program in "${others[@]}"; do
    cp "$programs/$program" "$app/Contents/MacOS"
done
"$root/packaging/notices.sh" "$app/Contents/Resources/licences"
plutil -lint "$app/Contents/Info.plist"
# "-" is the signature without a name. Apple silicon starts nothing unsigned.
for program in "${others[@]}"; do
    codesign --force --sign - --identifier "md.redstone.letter.${program#letter-}" "$app/Contents/MacOS/$program"
done
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"

python3 -m venv "$work/tools"
"$work/tools/bin/pip" install --quiet --only-binary :all: --require-hashes -r "$here/requirements.txt"
image=$out/letter-$version-macos-$processor.dmg
# The indexer of the system sometimes holds the new volume for a moment.
for wait in 5 15 30 0; do
    "$work/tools/bin/dmgbuild" -s "$here/window.py" -D "app=$app" -D "pictures=$here" Letter "$image" && break
    [ "$wait" != 0 ] || exit 1
    sleep "$wait"
done
hdiutil verify "$image"
