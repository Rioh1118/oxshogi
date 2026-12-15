#!/usr/bin/env bash
# `oxshogi` のユニットテストと回帰のテストを `wasm32-wasip1` でビルドし、wasmtime で走らせる。CI の wasm32 の job もこれを走らせる。
# ネイティブのテストでは見えない2つ（`usize` が 32 ビットなことと、スタックが小さいこと）を見る。
#
#   bash scripts/test-wasm32.sh [cargo test に渡す引数...]
#
# 要るもの: `rustup target add wasm32-wasip1`、wasmtime。
#
# テストは `data/` の題材をファイルから読む。パスは `env!("CARGO_MANIFEST_DIR")` で、ビルドした機械の絶対パスが入るので、
# リポジトリのルートを wasmtime に同じパスで見せる。

set -euo pipefail

cd "$(dirname "$0")/.." || exit 1

root=$(pwd)
export CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime run --dir=$root::$root"
exec cargo test --locked -p oxshogi --target wasm32-wasip1 "$@"
