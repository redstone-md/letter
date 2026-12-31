#!/usr/bin/env bash
# Copies the notices of everybody who made a part of Letter: they ask that these
# go with every copy. The settings show the same files.
# Usage: packaging/notices.sh <new folder>
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
app=$root/crates/letter-app/assets
mkdir "$1"
cp "$root/LICENSE" "$1/letter.txt"
cp "$root/crates/letter-attention/tools/second_opinion/LICENSES.md" "$1/small-reader.txt"
cp "$app/fonts/OFL.txt" "$1/onest-font.txt"
cp "$app/icons/LICENSE" "$1/lucide-icons.txt"
cp "$app/licences/libraries.txt" "$app/licences/compilers.txt" \
    "$app/licences/translation-models.txt" "$1"
