#!/usr/bin/env bash
# Asks a packed Letter for its version and its help.
# Usage: packaging/smoke/commands.sh <version> <path of letter-cli>
set -euo pipefail

told=$("$2" --version | tr -d '\r')
echo "$told"
[ "$told" = "letter $1" ] || { echo "::error::expected letter $1, got $told"; exit 1; }
help=$("$2" dry-run --help)
echo "$help"
[[ $help == *--minutes* ]] || { echo "::error::the help of the dry run is missing"; exit 1; }
