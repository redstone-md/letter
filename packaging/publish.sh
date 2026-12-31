#!/usr/bin/env bash
# Publishes the packages of a folder as a prerelease on GitHub, for the commit of the run.
#
#   packaging/publish.sh <version> <notes> <folder>
set -euo pipefail

tag=v$1
notes=$2
folder=$3

(cd "$folder" && sha256sum --check SHA256SUMS)
# A tag made on the web page of GitHub comes with a release that has no files.
if gh release view "$tag" >/dev/null 2>&1; then
  gh release upload "$tag" "$folder"/* --clobber
  gh release edit "$tag" --prerelease --title "Letter $1" --notes-file "$notes"
else
  gh release create "$tag" "$folder"/* --target "$GITHUB_SHA" --prerelease \
    --title "Letter $1" --notes-file "$notes"
fi
