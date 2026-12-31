#!/usr/bin/env bash
# Builds the program that translates mail for processors since about 2013 and
# lays it beside the others. Letter starts it only when the processor can run
# it, and translates by itself elsewhere, at about a third of the speed.
# Usage: packaging/translator.sh [folder of the programs] [Rust target]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
programs=${1:-$target/release}
triple=${2:-}
suffix=$([[ ${OS:-} != Windows_NT && $triple != *windows* ]] || echo .exe)
static=$([ "${OS:-}" != Windows_NT ] || echo " -C target-feature=+crt-static")

cd "$root"
# The settings of .cargo/config.toml count only while RUSTFLAGS is not set.
RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=x86-64-v3$static" \
  cargo build --release --locked -p letter-translator --target-dir "$target/v3" ${triple:+--target "$triple"}
cp "$target/v3/${triple:+$triple/}release/letter-translator$suffix" "$programs/letter-translator$suffix"
