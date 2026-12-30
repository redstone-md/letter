#!/usr/bin/env bash
# Writes the section of one version in CHANGELOG.md for a release on GitHub, where
# each end of a line would show as a break. It needs pandoc.
# Usage: packaging/release-notes.sh <version>
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
section=$(awk -v head="## [$1]" '
    /^## / || /^\[[^]]+\]: / { inside = index($0, head) == 1; next }
    inside' "$root/CHANGELOG.md")
[[ $section == *[![:space:]]* ]] || { echo "CHANGELOG.md has no section [$1]" >&2; exit 1; }
pandoc --from gfm --to gfm --wrap none <<<"$section"
cat <<END

How to install it, and what Windows and macOS say about a program without a paid signature: [docs/install.md](https://github.com/redstone-md/letter/blob/v$1/docs/install.md). \`SHA256SUMS\` holds the checksums of all files.
END
