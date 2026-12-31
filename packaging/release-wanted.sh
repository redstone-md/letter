#!/usr/bin/env bash
# Says whether this run of the workflow builds the packages: "true" or "false".
# On main it does so only for a version that has no release yet.
#
#   packaging/release-wanted.sh <version>
set -euo pipefail

version=$1
if [ "$GITHUB_REF" = refs/heads/main ]; then
  # Asked on a line of its own: a failure stops the run and does not pass for "no release yet".
  released=$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases" --jq '.[].tag_name')
  if grep -qxF "v$version" <<<"$released"; then
    echo false
    exit
  fi
fi
echo true
