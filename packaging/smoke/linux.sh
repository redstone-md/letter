#!/usr/bin/env bash
# Opens the demo on a screen of its own and takes a picture. It needs xvfb, xauth,
# xdotool, imagemagick and a Vulkan or OpenGL driver.
# Usage: packaging/smoke/linux.sh <path of letter> <picture.png>
set -euo pipefail

if [ -z "${LETTER_SMOKE_SCREEN:-}" ]; then
    LETTER_SMOKE_SCREEN=1 exec xvfb-run --auto-servernum \
        --server-args="-screen 0 1440x900x24" "$0" "$@"
fi
log=${2%.png}.log
"$1" --demo >"$log" 2>&1 &
letter=$!
trap 'kill $letter 2>/dev/null || true' EXIT
sleep 15
if ! kill -0 "$letter" 2>/dev/null; then
    cat "$log"
    echo "::error::letter --demo ended before its window was looked at"
    exit 1
fi
import -window root "$2"
cat "$log"
xdotool search --onlyvisible --name '^Letter' >/dev/null || { echo "::error::no window of Letter"; exit 1; }
colours=$(convert "$2" -format %k info:)
echo "$colours colours on the screen"
[ "$colours" -gt 100 ] || { echo "::error::the window is empty"; exit 1; }
