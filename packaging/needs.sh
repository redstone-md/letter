#!/usr/bin/env bash
# Shows what the built programs need from the system, and stops when it is more
# than everybody has.
# Usage: packaging/needs.sh <folder of the programs>
set -euo pipefail

cd "$1"
case ${RUNNER_OS:-$(uname -s)} in
    Windows)
        for program in letter.exe letter-cli.exe letter-translator.exe; do
            needed=$("/c/Program Files/LLVM/bin/llvm-objdump.exe" -p "$program" | grep 'DLL Name')
            echo "$program" && echo "$needed"
            if grep -iE 'vcruntime|msvcp|api-ms-win-crt' <<<"$needed"; then
                echo "::error::$program needs the runtime of Visual C++"
                exit 1
            fi
        done
        # Without the manifest of GPUI the window is blurred or does not open.
        grep -qaF PerMonitorV2 letter.exe || { echo "::error::no manifest"; exit 1; }
        ;;
    macOS | Darwin)
        programs=(letter letter-cli)
        [ ! -f letter-translator ] || programs+=(letter-translator)
        otool -L "${programs[@]}"
        if otool -L "${programs[@]}" | grep '^[[:space:]]' | grep -vE '^[[:space:]]+(/usr/lib|/System)/'; then
            echo "::error::a library is not part of macOS"
            exit 1
        fi
        ;;
    Linux)
        ldd letter
        echo "glibc: $(objdump -T letter letter-cli letter-translator | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
        ;;
esac
