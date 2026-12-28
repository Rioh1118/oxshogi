#!/usr/bin/env bash
# `oxshogi` のテストを `wasm32-wasip1` でビルドし、wasmtime で実行する。
# `usize` が 32 ビットであることと、スタックが小さいことによる不具合を見つける。
#
#   bash scripts/test-wasm32.sh [cargo test に渡す引数...]
#
# 必要なもの: `rustup target add wasm32-wasip1`、wasmtime

set -euo pipefail

cd "$(dirname "$0")/.." || exit 1

root=$(pwd)
# テストはビルドしたときの絶対パスで題材を読むため、wasmtime の中でも同じパスを使えるようにする。
export CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime run --dir=$root::$root"
exec cargo test --locked -p oxshogi --target wasm32-wasip1 "$@"
