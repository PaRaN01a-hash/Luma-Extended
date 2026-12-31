#!/bin/bash
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd -P)"
cd "$ROOT"
BASE="$ROOT/.build/toolchain"
export CARGO_HOME="$BASE/cargo-home"
export RUSTUP_HOME="$BASE/rustup-home"
export COREPACK_HOME="$BASE/corepack-home"
export WEBOS_NDK="$BASE/webos-sdk"
export PATH="$BASE/tools/node-v22.16.0-linux-arm64/bin:$BASE/tools/font-tools/usr/bin:$CARGO_HOME/bin:$WEBOS_NDK/bin:$PATH"
export LD_LIBRARY_PATH="$WEBOS_NDK/lib:$BASE/tools/font-tools/usr/lib/aarch64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PYTHONPATH="$BASE/tools/pydeps${PYTHONPATH:+:$PYTHONPATH}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-2}"
test -x "$WEBOS_NDK/bin/arm-webos-linux-gnueabi-gcc"
test -f "$ROOT/node_modules/@webos-tools/cli/bin/ares-package.js"
node tools/assets.mjs
sh tools/build-webos.sh
node tools/package.mjs
