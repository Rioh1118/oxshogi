#!/usr/bin/env bash
# WASM のパッケージ（`crates/oxshogi-wasm/pkg/`）を作り、検査する。
#
#   bash scripts/build-wasm.sh
#
# 必要なもの: `rustup target add wasm32-unknown-unknown`、jq、Node、npm、`Cargo.lock` の wasm-bindgen と同じバージョンの
# wasm-bindgen-cli（`cargo install wasm-bindgen-cli --version <バージョン> --locked`）

set -euo pipefail

cd "$(dirname "$0")/.." || exit 1

target=wasm32-unknown-unknown
package=crates/oxshogi-wasm
out=$package/pkg

# 要件 20: USI と定跡の crate に依存しないことを検査する。`-e normal` は、開発用とビルド用の依存を除く。
tree=$(cargo tree -p oxshogi-wasm --target "$target" -e normal --prefix none)
if printf '%s\n' "$tree" | grep -E '^oxshogi-(usi|book) '; then
  echo "oxshogi-wasm depends on oxshogi-usi or oxshogi-book (requirement 20)" >&2
  exit 1
fi

# wasm-bindgen-cli のバージョンが crate と異なると、JavaScript を生成できない。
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
# `--remove-name-section` は `.wasm` を小さくする。スタックトレースの関数名は番号になる。
wasm-bindgen --target web --remove-name-section --out-dir "$out" "target/$target/wasm-release/oxshogi_wasm.wasm"

wasm=$out/oxshogi_wasm_bg.wasm
printf 'size: %s bytes, gzip -9: %s bytes (%s)\n' "$(wc -c < "$wasm" | tr -d ' ')" "$(gzip -9 -c "$wasm" | wc -c | tr -d ' ')" "$wasm"

# 生成した型と、JavaScript からの呼び出しを検査する。
npm ci --prefix "$package/js" --no-audit --no-fund --loglevel=error
"$package/js/node_modules/.bin/tsc" -p "$package/js"
node --test "$package"/js/*.test.mjs
