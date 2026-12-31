#!/usr/bin/env bash
# Unpacks or installs the package in dist as its users do, on a machine of
# GitHub, and tells the next steps in PROGRAMS where the programs lie.
# Usage: packaging/smoke/unpack.sh <version>
set -euo pipefail

version=$1
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p pictures
case $RUNNER_OS in
    Windows)
        7z x "dist/letter-$version-windows-x64.zip"
        programs=letter-$version
        ;;
    macOS)
        image=$RUNNER_TEMP/image
        hdiutil attach -nobrowse -mountpoint "$image" dist/*.dmg
        ls -A "$image"
        [ -s "$image/.DS_Store" ] && [ -s "$image/.background.tiff" ] ||
            { echo "::error::the window of the image has no picture"; exit 1; }
        codesign --verify --strict --verbose=2 "$image/Letter.app"
        cp -R "$image/Letter.app" .
        hdiutil detach "$image"
        codesign --verify --strict --verbose=2 Letter.app
        programs=Letter.app/Contents/MacOS
        ;;
    Linux)
        sudo apt-get update
        sudo apt-get install -y --no-install-recommends appstream desktop-file-utils \
            imagemagick mesa-vulkan-drivers xauth xdotool xvfb zstd
        tar -xzf dist/*.tar.gz
        "$here/commands.sh" "$version" "letter-$version/letter-cli"
        sudo apt-get install -y --no-install-recommends ./dist/*.deb
        # The window program needs the libraries that came with the package.
        "$here/translator.sh" "letter-$version"
        desktop-file-validate /usr/share/applications/md.redstone.letter.desktop
        # The one of Ubuntu 22.04 is older than some of the words.
        [ "$ImageOS" = ubuntu22 ] || appstreamcli validate --no-net /usr/share/metainfo/md.redstone.letter.metainfo.xml
        programs=/usr/bin
        ;;
esac
echo "PROGRAMS=$programs" >>"$GITHUB_ENV"
