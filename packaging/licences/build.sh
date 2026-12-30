#!/usr/bin/env bash
# Writes the notices of all libraries in Letter, after a change of Cargo.lock.
# It needs cargo-about 0.9 and takes some minutes.
# Usage: packaging/licences/build.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$root/crates/letter-app/assets/licences/libraries.txt
notices=$(mktemp)
trap 'rm "$notices"' EXIT

cargo about generate --locked --manifest-path "$root/crates/letter-app/Cargo.toml" \
    --config "$here/about.toml" "$here/libraries.hbs" --output-file "$notices"
# The crates of Letter itself are not libraries, and some notices end lines
# with spaces or carriage returns.
grep -v '^- letter-' "$notices" | sed 's/[[:space:]]*$//' | cat -s >"$out"
