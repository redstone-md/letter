#!/usr/bin/env bash
# Makes the setup program out of a folder with letter.exe, letter-cli.exe,
# letter-translator.exe and licences. It fetches Inno Setup in the version below
# and keeps it out of the system. Works in the bash of Git for Windows.
# Usage: packaging/windows/setup.sh <version> <folder with the programs> <folder for the setup>
set -euo pipefail

version=$1
here=$(cd "$(dirname "$0")" && pwd)
programs=$(cd "$2" && pwd)
out=$(cd "$3" && pwd)
inno=7.1.1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The bash of Git takes a folder "inno" beside "inno.exe" for that program.
curl -fsSL --retry 3 -o "$work/fetched.exe" \
    "https://github.com/jrsoftware/issrc/releases/download/is-${inno//./_}/innosetup-$inno-x64.exe"
echo "8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0  $work/fetched.exe" |
    sha256sum --check --quiet

# The shell of Git would take an option with a slash for a path.
export MSYS2_ARG_CONV_EXCL='*'
"$work/fetched.exe" /PORTABLE=1 /CURRENTUSER /VERYSILENT /SUPPRESSMSGBOXES /NORESTART \
    "/DIR=$(cygpath -w "$work/inno")"
"$work/inno/ISCC.exe" /Qp "/DVersion=$version" "/DPrograms=$(cygpath -w "$programs")" \
    "/O$(cygpath -w "$out")" "$(cygpath -w "$here/setup.iss")"
