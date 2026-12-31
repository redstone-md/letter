#!/usr/bin/env bash
# Stops when a built program needs something that the system of a user may lack.
#
#   packaging/needs.sh <folder with the programs>
set -euo pipefail

cd "$1"
case $RUNNER_OS in
  Windows)
    for program in letter.exe letter-cli.exe; do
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
  macOS)
    otool -L letter letter-cli
    if otool -L letter letter-cli | grep '^[[:space:]]' | grep -vE '^[[:space:]]+(/usr/lib|/System)/'; then
      echo "::error::a library is not part of macOS"
      exit 1
    fi
    ;;
  Linux)
    ldd letter
    echo "glibc: $(objdump -T letter letter-cli | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
    ;;
esac
