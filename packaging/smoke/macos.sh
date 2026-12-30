#!/usr/bin/env bash
# Opens the demo and takes a picture, where the system lets it. It needs the
# command line tools of Xcode.
# Usage: packaging/smoke/macos.sh <path of letter> <picture.png>
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# Letter draws with Metal, and the virtual Intel machines may have none.
metal=0
swift "$here/macos.swift" metal || metal=$?
if [ "$metal" = 3 ] && [ "$(uname -m)" = x86_64 ]; then
    echo "::warning::this Intel machine has no Metal, so the window was not tried"
    exit 0
elif [ "$metal" != 0 ]; then
    echo "::error::looking for Metal ended with $metal"
    exit 1
fi
log=${2%.png}.log
"$1" --demo >"$log" 2>&1 &
letter=$!
trap 'kill $letter 2>/dev/null || true' EXIT
# A slow machine needs a minute to prepare the shaders for the first window.
for _ in $(seq 18); do
    sleep 5
    kill -0 "$letter" 2>/dev/null || break
    ! swift "$here/macos.swift" window "$letter" || break
done
sleep 5
if ! kill -0 "$letter" 2>/dev/null; then
    cat "$log"
    echo "::error::letter --demo ended before its window was looked at"
    exit 1
fi
screencapture -x "$2" || echo "::warning::the system allowed no picture of the screen"
cat "$log"
swift "$here/macos.swift" window "$letter" || { echo "::error::no window of Letter"; exit 1; }
