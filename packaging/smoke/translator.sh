#!/usr/bin/env bash
# Tries the two helpers that translate mail: the one inside of Letter, and the
# faster one beside it. Each has to answer, and to translate a sentence with a
# real language when that can be fetched. It needs curl and zstd for the latter.
# Usage: packaging/smoke/translator.sh <folder of the programs>
set -euo pipefail

programs=$(cd "$1" && pwd)
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
suffix=$([ "${OS:-}" != Windows_NT ] || echo .exe)

# Ukrainian to English, one of the smallest.
fetch() {
    local list=$root/crates/letter-translate/data/models.toml origin line path sum
    command -v zstd >/dev/null || return 1
    origin=$(sed -n 's/^origin = "\(.*\)"$/\1/p' "$list")
    for name in model vocab; do
        line=$(grep -A 5 '^from = "uk"$' "$list" | grep "^$name = ")
        path=$(sed 's/.*{ path = "\([^"]*\)".*/\1/' <<<"$line")
        sum=$(sed 's/.* sha256 = "\([^"]*\)".*/\1/' <<<"$line")
        curl -fsSL --retry 3 --max-time 180 -o "$work/$name.zst" "$origin$path" || return 1
        zstd -dq "$work/$name.zst" -o "$work/$name"
        echo "$sum  $work/$name" | shasum -a 256 --check --status || return 1
    done
}

models=
if fetch; then
    folder=$([ -z "$suffix" ] && echo "$work" || cygpath -m "$work")
    models="\"$folder\""
else
    echo "::warning::no language could be fetched, so no sentence is translated"
fi

try() {
    local told
    told=$(printf '%s\n' "{\"load\":[$models]}" \
        '{"id":7,"text":"Дякуємо за ваше замовлення.","ranges":[]}' | "$@" | tr -d '\r') ||
        { echo "::error::$1 did not end well"; exit 1; }
    echo "$(basename "$1"): $told"
    [[ $told == '{"id":7,'* ]] || { echo "::error::$1 gave no answer"; exit 1; }
    [ -z "$models" ] || [[ $told == *order* ]] || { echo "::error::$1 did not translate"; exit 1; }
}

try "$programs/letter$suffix" --translate-lines
fast=$programs/letter-translator$suffix
if [ -f "$fast" ]; then
    try "$fast"
elif [ "$(uname -m)" = x86_64 ]; then
    echo "::error::the fast helper is missing"
    exit 1
fi
