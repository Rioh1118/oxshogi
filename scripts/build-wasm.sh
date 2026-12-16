#!/usr/bin/env bash
# WASM のパッケージ（`crates/oxshogi-wasm/pkg/`）を作り、検査する。CI の WASM の job もこれを走らせる。
#
#   bash scripts/build-wasm.sh
#
# 要るもの: `rustup target add wasm32-unknown-unknown`、`Cargo.lock` の wasm-bindgen と同じ版の wasm-bindgen-cli
# （`cargo install wasm-bindgen-cli --version <版> --locked`）、jq、Node と npm。
#
# 1. `oxshogi-wasm` の依存の木に `oxshogi-usi`・`oxshogi-book` が無いこと（要件 20）
# 2. `wasm-release` の設定（workspace の `Cargo.toml`）でビルドし、wasm-bindgen で JS と `.d.ts` を書き出す。
#    名前の節（WASM の関数名）は消す。消すと、WASM の中のスタックの関数名が番号になる
# 3. 大きさを出す（`.wasm` のバイト数と、gzip した数）
# 4. 書き出した `.d.ts` を tsc で読み、Node のテスト（`crates/oxshogi-wasm/js/*.test.mjs`）を走らせる

set -euo pipefail

cd "$(dirname "$0")/.." || exit 1

target=wasm32-unknown-unknown
package=crates/oxshogi-wasm
out=$package/pkg

# 1. 依存の木。`-e normal` で、ビルドに載る依存だけを見る。
tree=$(cargo tree -p oxshogi-wasm --target "$target" -e normal --prefix none)
if printf '%s\n' "$tree" | grep -E '^oxshogi-(usi|book) '; then
  echo "oxshogi-wasm depends on oxshogi-usi or oxshogi-book (requirement 20)" >&2
  exit 1
fi

# 2. wasm-bindgen-cli の版は、crate の版と一致しないと書き出しを拒む。
expected=$(cargo metadata --format-version 1 --locked | jq -r '.packages[] | select(.name == "wasm-bindgen") | .version')
if ! command -v wasm-bindgen > /dev/null; then
  echo "wasm-bindgen-cli is not installed: cargo install wasm-bindgen-cli --version $expected --locked" >&2
  exit 1
fi
actual=$(wasm-bindgen --version | awk '{ print $2 }')
if [ "$expected" != "$actual" ]; then
  echo "wasm-bindgen-cli is $actual, Cargo.lock has $expected: cargo install wasm-bindgen-cli --version $expected --locked" >&2
  exit 1
fi
cargo build --locked --profile wasm-release --target "$target" -p oxshogi-wasm
rm -rf "$out"
wasm-bindgen --target web --remove-name-section --out-dir "$out" "target/$target/wasm-release/oxshogi_wasm.wasm"

# 3. 大きさ。
wasm=$out/oxshogi_wasm_bg.wasm
printf 'size: %s bytes, gzip -9: %s bytes (%s)\n' "$(wc -c < "$wasm" | tr -d ' ')" "$(gzip -9 -c "$wasm" | wc -c | tr -d ' ')" "$wasm"

# 4. 型と呼び出し。tsc の版は package-lock.json が決める。テストは Node の組み込みの test runner で走らせ、
#    WASM は `initSync` で同期で初期化する（`js/load.mjs`）。
npm ci --prefix "$package/js" --no-audit --no-fund --loglevel=error
"$package/js/node_modules/.bin/tsc" -p "$package/js"
node --test "$package"/js/*.test.mjs
